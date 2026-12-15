//! The Discord side: slash commands, buttons, select menus.
//!
//! Logs carry only ids, counts and error codes – never a password, TOTP
//! seed or code, note, the bot key or the token.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use keystead_core::discord::{self, BotFile, BotItem, BotItemKind};
use serenity::all::{
    ActionRowComponent, ButtonStyle, Colour, Command, CommandInteraction, CommandOptionType,
    ComponentInteraction, ComponentInteractionDataKind, Context, CreateActionRow,
    CreateAllowedMentions, CreateAutocompleteResponse, CreateButton, CreateCommand,
    CreateCommandOption, CreateEmbed, CreateEmbedFooter, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    EditInteractionResponse, EventHandler, GuildId, InputTextStyle, Interaction, ModalInteraction,
    Ready, ResolvedValue, UserId,
};
use tracing::{error, info, warn};

use crate::botfile::{BotSource, Refresh};
use crate::config::{Config, MAX_SHARE_TTL_HOURS};
use crate::format::{self, Card, CardFor, TotpView};
use crate::newitem::{self, Form, NewOptions};
use crate::search;
use crate::shares::{self, Share, ShareDenied, ShareStore};

const PICK_ID: &str = "ks:pick";
const SHARE_PREFIX: &str = "ks:share:";
const HINT_PREFIX: &str = "ks:hint:";
const NEW_PREFIX: &str = "ks:new:";
/// How long the options of a `/neu` wait for its form.
const PENDING_TTL_MS: i64 = 60 * 60 * 1000;
const PENDING_MAX: usize = 50;
const COLOUR: Colour = Colour::new(0x2f6fed);

/// How often the bot file is checked without a command.
pub const POLL_INTERVAL: Duration = Duration::from_secs(30);

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// The options of a `/neu` whose form is still open.
struct PendingNew {
    token: String,
    user: u64,
    options: NewOptions,
    created_at: i64,
}

/// Everything the handlers share.
pub struct State {
    pub config: Config,
    source: Mutex<BotSource>,
    shares: Mutex<ShareStore>,
    pending: Mutex<Vec<PendingNew>>,
}

impl State {
    pub fn new(config: Config) -> Self {
        let source = BotSource::new(config.bot_file.clone(), config.key.clone());
        State {
            config,
            source: Mutex::new(source),
            shares: Mutex::new(ShareStore::new()),
            pending: Mutex::new(Vec::new()),
        }
    }

    /// New items in the inbox the desktop app has not taken over yet.
    pub fn waiting(&self) -> usize {
        std::fs::read_dir(&self.config.inbox)
            .map(|entries| {
                entries
                    .flatten()
                    .filter(|e| {
                        e.path().extension().and_then(|x| x.to_str())
                            == Some(discord::BOT_REQUEST_EXT)
                    })
                    .count()
            })
            .unwrap_or(0)
    }

    /// The current bot file, re-read first if it changed on disk.
    pub fn file(&self) -> Option<Arc<BotFile>> {
        let mut src = lock(&self.source);
        match src.refresh() {
            Refresh::Unchanged => {}
            Refresh::Loaded(n) => info!(items = n, "bot file loaded"),
            Refresh::Failed(code) => warn!(
                path = %src.path().display(),
                error = %code,
                kept_last_good = src.current().is_some(),
                "bot file could not be read"
            ),
        }
        src.current()
    }

    /// Re-reads the file if needed and drops long-expired shares.
    pub fn tick(&self) {
        let _ = self.file();
        let now = now_ms();
        lock(&self.shares).prune(now);
        lock(&self.pending).retain(|p| now - p.created_at < PENDING_TTL_MS);
    }
}

pub struct Handler {
    pub state: Arc<State>,
}

/// The slash commands.
pub fn commands() -> Vec<CreateCommand> {
    let eintrag = |desc: &str| {
        CreateCommandOption::new(CommandOptionType::String, "eintrag", desc)
            .required(true)
            .set_autocomplete(true)
    };
    let text =
        |name: &str, desc: &str| CreateCommandOption::new(CommandOptionType::String, name, desc);
    vec![
        CreateCommand::new("suche")
            .description("Logins und Notizen suchen")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "begriff",
                    "Name, Benutzername, Webseite, Ordner oder Tag",
                )
                .required(true),
            ),
        CreateCommand::new("zeige")
            .description("Einen Eintrag anzeigen (nur für dich sichtbar)")
            .add_option(eintrag("Der Eintrag")),
        CreateCommand::new("teilen")
            .description("Einen Login mit jemandem teilen")
            .add_option(eintrag("Der Eintrag, den du teilen willst"))
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "empfaenger", "Wer ihn bekommt")
                    .required(true),
            )
            .add_option(
                CreateCommandOption::new(CommandOptionType::String, "art", "Wie geteilt wird")
                    .required(true)
                    .add_string_choice("Im Server", "server")
                    .add_string_choice("Per DM", "dm"),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "stunden",
                    "Wie lange die Freigabe im Server gilt (Stunden)",
                )
                .min_int_value(1)
                .max_int_value(u64::from(MAX_SHARE_TTL_HOURS)),
            ),
        CreateCommand::new("neu")
            .description("Neuen Login oder eine Notiz in Keystead anlegen")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::String,
                    "typ",
                    "Was angelegt wird (Standard: Login)",
                )
                .add_string_choice("Login", "login")
                .add_string_choice("Notiz", "note"),
            )
            .add_option(text(
                "ordner",
                "Ordner (wird angelegt, wenn es ihn noch nicht gibt)",
            ))
            .add_option(text("tags", "Tags, mit Komma getrennt"))
            .add_option(CreateCommandOption::new(
                CommandOptionType::Boolean,
                "favorit",
                "Als Favorit markieren",
            ))
            .add_option(text(
                "totp",
                "Schlüssel für Einmalcodes (TOTP) oder otpauth://-Link",
            ))
            .add_option(text(
                "sso_anbieter",
                "Anmeldung über … (z. B. Microsoft, Google)",
            ))
            .add_option(text("sso_konto", "Konto, mit dem du dich dort anmeldest"))
            .add_option(text("felder", "Zusätzliche Felder: Name=Wert; Name2=Wert2"))
            .add_option(text(
                "geheime_felder",
                "Verdeckte Felder: Name=Wert; Name2=Wert2",
            )),
        CreateCommand::new("status").description("Zustand des Keystead-Bots"),
    ]
}

fn embed(card: &Card) -> CreateEmbed {
    let mut e = CreateEmbed::new()
        .title(card.title.clone())
        .colour(COLOUR)
        .footer(CreateEmbedFooter::new(card.footer.clone()));
    if let Some(d) = &card.description {
        e = e.description(d.clone());
    }
    for f in &card.fields {
        e = e.field(f.name.clone(), f.value.clone(), f.inline);
    }
    e
}

fn ephemeral(content: impl Into<String>) -> CreateInteractionResponse {
    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .content(content)
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new()),
    )
}

/// The owner's item card with the "Teilen" button.
fn owner_card_response(item: &BotItem) -> CreateInteractionResponse {
    let card = format::item_card(item, &TotpView::now(&item.totp), CardFor::Owner);
    let mut msg = CreateInteractionResponseMessage::new()
        .embed(embed(&card))
        .ephemeral(true)
        .allowed_mentions(CreateAllowedMentions::new());
    let custom_id = format!("{HINT_PREFIX}{}", item.id);
    if custom_id.len() <= 100 {
        msg = msg.components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
            custom_id,
        )
        .label("Teilen")
        .style(ButtonStyle::Secondary)])]);
    }
    CreateInteractionResponse::Message(msg)
}

fn str_opt<'a>(cmd: &'a CommandInteraction, name: &str) -> Option<&'a str> {
    cmd.data
        .options
        .iter()
        .find(|o| o.name == name)?
        .value
        .as_str()
}

fn bool_opt(cmd: &CommandInteraction, name: &str) -> Option<bool> {
    cmd.data
        .options
        .iter()
        .find(|o| o.name == name)?
        .value
        .as_bool()
}

fn int_opt(cmd: &CommandInteraction, name: &str) -> Option<i64> {
    cmd.data
        .options
        .iter()
        .find(|o| o.name == name)?
        .value
        .as_i64()
}

#[serenity::async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        info!(bot_user = ready.user.id.get(), "connected to Discord");
        info!(
            invite = %crate::format::invite_url(ready.application.id.get()),
            "invite link (open it to add the bot to your server)"
        );
        let result = match self.state.config.guild_id {
            Some(g) => GuildId::new(g)
                .set_commands(&ctx.http, commands())
                .await
                .map(|c| (c.len(), "guild")),
            None => Command::set_global_commands(&ctx.http, commands())
                .await
                .map(|c| (c.len(), "global")),
        };
        match result {
            Ok((n, scope)) => info!(commands = n, scope, "slash commands registered"),
            Err(e) => error!(error = %e, "registering slash commands failed"),
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        match interaction {
            Interaction::Command(cmd) => self.on_command(&ctx, &cmd).await,
            Interaction::Autocomplete(ac) => self.on_autocomplete(&ctx, &ac).await,
            Interaction::Component(comp) => self.on_component(&ctx, &comp).await,
            Interaction::Modal(modal) => self.on_modal(&ctx, &modal).await,
            _ => {}
        }
    }
}

impl Handler {
    fn is_owner(&self, user: UserId) -> bool {
        self.state.config.is_owner(user.get())
    }

    async fn reply_cmd(
        &self,
        ctx: &Context,
        cmd: &CommandInteraction,
        r: CreateInteractionResponse,
    ) {
        if let Err(e) = cmd.create_response(&ctx.http, r).await {
            warn!(command = %cmd.data.name, error = %e, "answer failed");
        }
    }

    async fn reply_comp(
        &self,
        ctx: &Context,
        comp: &ComponentInteraction,
        r: CreateInteractionResponse,
    ) {
        if let Err(e) = comp.create_response(&ctx.http, r).await {
            warn!(error = %e, "answer to a button/menu failed");
        }
    }

    async fn on_command(&self, ctx: &Context, cmd: &CommandInteraction) {
        info!(command = %cmd.data.name, user = cmd.user.id.get(), "command");
        if !self.is_owner(cmd.user.id) {
            return self.reply_cmd(ctx, cmd, ephemeral(format::NO_ACCESS)).await;
        }
        let file = self.state.file();
        if cmd.data.name == "status" {
            let active = lock(&self.state.shares).active(now_ms());
            let text = format::status_text(file.as_deref(), active, self.state.waiting());
            return self.reply_cmd(ctx, cmd, ephemeral(text)).await;
        }
        if cmd.data.name == "neu" {
            // Works without a bot file: it only writes into the inbox.
            return self.cmd_new(ctx, cmd).await;
        }
        let Some(file) = file else {
            return self.reply_cmd(ctx, cmd, ephemeral(format::NO_FILE)).await;
        };
        match cmd.data.name.as_str() {
            "suche" => self.cmd_search(ctx, cmd, &file).await,
            "zeige" => {
                let r = match search::resolve(&file.items, str_opt(cmd, "eintrag").unwrap_or("")) {
                    Some(item) => owner_card_response(item),
                    None => ephemeral(format::NOT_FOUND),
                };
                self.reply_cmd(ctx, cmd, r).await
            }
            "teilen" => self.cmd_share(ctx, cmd, &file).await,
            _ => {}
        }
    }

    /// `/neu`: keeps the options and opens the form for the rest.
    async fn cmd_new(&self, ctx: &Context, cmd: &CommandInteraction) {
        let opt = |name: &str| str_opt(cmd, name).unwrap_or("").to_owned();
        let kind = if str_opt(cmd, "typ") == Some("note") {
            BotItemKind::Note
        } else {
            BotItemKind::Login
        };
        let options = NewOptions {
            kind,
            folder: opt("ordner"),
            tags: opt("tags"),
            favorite: bool_opt(cmd, "favorit").unwrap_or(false),
            totp: opt("totp"),
            sso_provider: opt("sso_anbieter"),
            sso_account: opt("sso_konto"),
            fields: opt("felder"),
            hidden_fields: opt("geheime_felder"),
        };
        let token = match shares::new_share_id() {
            Ok(id) => id,
            Err(e) => {
                error!(error = %e.code(), "no random form id");
                return self.reply_cmd(ctx, cmd, ephemeral(format::ERROR)).await;
            }
        };
        {
            let now = now_ms();
            let mut pending = lock(&self.state.pending);
            pending.retain(|p| now - p.created_at < PENDING_TTL_MS);
            if pending.len() >= PENDING_MAX {
                pending.remove(0);
            }
            pending.push(PendingNew {
                token: token.clone(),
                user: cmd.user.id.get(),
                options,
                created_at: now,
            });
        }
        let input = |style, label: &str, id: &str, required: bool, max: u16| {
            CreateActionRow::InputText(
                CreateInputText::new(style, label, id)
                    .required(required)
                    .max_length(max),
            )
        };
        let short = InputTextStyle::Short;
        let mut rows = vec![input(short, "Name", newitem::F_NAME, true, 200)];
        let title = if kind == BotItemKind::Login {
            rows.push(input(
                short,
                "Benutzername",
                newitem::F_USERNAME,
                false,
                500,
            ));
            rows.push(input(short, "Passwort", newitem::F_PASSWORD, false, 1000));
            rows.push(input(
                short,
                "Webseite(n), mit Leerzeichen getrennt",
                newitem::F_URIS,
                false,
                1000,
            ));
            rows.push(input(
                InputTextStyle::Paragraph,
                "Notizen",
                newitem::F_NOTES,
                false,
                4000,
            ));
            "Neuer Login"
        } else {
            rows.push(input(
                InputTextStyle::Paragraph,
                "Notiz",
                newitem::F_NOTES,
                true,
                4000,
            ));
            "Neue Notiz"
        };
        let modal = CreateModal::new(format!("{NEW_PREFIX}{token}"), title).components(rows);
        self.reply_cmd(ctx, cmd, CreateInteractionResponse::Modal(modal))
            .await
    }

    /// The form of `/neu` was sent: the item goes into the inbox.
    async fn on_modal(&self, ctx: &Context, modal: &ModalInteraction) {
        let Some(token) = modal.data.custom_id.strip_prefix(NEW_PREFIX) else {
            return;
        };
        let user = modal.user.id.get();
        let text = if !self.is_owner(modal.user.id) {
            format::NO_ACCESS.to_owned()
        } else {
            let mut form = Form::default();
            let mut is_login = false;
            for row in &modal.data.components {
                for component in &row.components {
                    let ActionRowComponent::InputText(input) = component else {
                        continue;
                    };
                    let value = input.value.clone().unwrap_or_default();
                    match input.custom_id.as_str() {
                        newitem::F_NAME => form.name = value,
                        newitem::F_USERNAME => form.username = value,
                        newitem::F_PASSWORD => {
                            is_login = true;
                            form.password = value;
                        }
                        newitem::F_URIS => form.uris = value,
                        newitem::F_NOTES => form.notes = value,
                        _ => {}
                    }
                }
            }
            let pending = {
                let mut pending = lock(&self.state.pending);
                pending
                    .iter()
                    .position(|p| p.token == token && p.user == user)
                    .map(|i| pending.remove(i))
            };
            let options_lost = pending.is_none();
            let options = pending.map(|p| p.options).unwrap_or_else(|| NewOptions {
                kind: if is_login {
                    BotItemKind::Login
                } else {
                    BotItemKind::Note
                },
                ..Default::default()
            });
            match newitem::build(&options, &form) {
                None => format::NEW_NO_NAME.to_owned(),
                Some(item) => {
                    let request = discord::new_request(item, now_ms());
                    match discord::write_bot_request(
                        &self.state.config.inbox,
                        &self.state.config.key,
                        &request,
                    ) {
                        Ok(_) => {
                            info!(user, kind = ?options.kind, "new item put into the inbox");
                            let mut text = format::new_item_saved(&request.item.name);
                            if options_lost {
                                text.push_str("\n\n");
                                text.push_str(format::NEW_OPTIONS_LOST);
                            }
                            text
                        }
                        Err(e) => {
                            warn!(error = %e.code(), "writing a new item into the inbox failed");
                            format::NEW_FAILED.to_owned()
                        }
                    }
                }
            }
        };
        if let Err(e) = modal.create_response(&ctx.http, ephemeral(text)).await {
            warn!(error = %e, "answer to the form failed");
        }
    }

    async fn cmd_search(&self, ctx: &Context, cmd: &CommandInteraction, file: &BotFile) {
        let query = str_opt(cmd, "begriff").unwrap_or("");
        let total = search::search(&file.items, query, usize::MAX).len();
        let hits = search::search(&file.items, query, search::MAX_RESULTS);
        let header = format::search_header(query, hits.len(), total);
        if hits.is_empty() {
            return self.reply_cmd(ctx, cmd, ephemeral(header)).await;
        }
        let options: Vec<CreateSelectMenuOption> = hits
            .iter()
            .filter(|i| !i.id.is_empty() && i.id.len() <= 100)
            .map(|i| {
                CreateSelectMenuOption::new(format::item_label(i), i.id.clone())
                    .description(format::item_hint(i))
            })
            .collect();
        if options.is_empty() {
            return self.reply_cmd(ctx, cmd, ephemeral(header)).await;
        }
        let menu = CreateSelectMenu::new(PICK_ID, CreateSelectMenuKind::String { options })
            .placeholder("Eintrag auswählen …");
        let msg = CreateInteractionResponseMessage::new()
            .content(header)
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new())
            .components(vec![CreateActionRow::SelectMenu(menu)]);
        self.reply_cmd(ctx, cmd, CreateInteractionResponse::Message(msg))
            .await
    }

    async fn cmd_share(&self, ctx: &Context, cmd: &CommandInteraction, file: &BotFile) {
        let Some(item) = search::resolve(&file.items, str_opt(cmd, "eintrag").unwrap_or("")) else {
            return self.reply_cmd(ctx, cmd, ephemeral(format::NOT_FOUND)).await;
        };
        let recipient = cmd.data.options().into_iter().find_map(|o| match o.value {
            ResolvedValue::User(u, _) if o.name == "empfaenger" => Some((u.id, u.bot)),
            _ => None,
        });
        let Some((recipient, is_bot)) = recipient else {
            return self.reply_cmd(ctx, cmd, ephemeral(format::ERROR)).await;
        };
        if is_bot {
            return self.reply_cmd(ctx, cmd, ephemeral(format::NO_BOTS)).await;
        }
        let owner = cmd.user.id;
        if str_opt(cmd, "art") == Some("dm") {
            return self.share_dm(ctx, cmd, item, owner, recipient).await;
        }
        if cmd.guild_id.is_none() {
            return self
                .reply_cmd(ctx, cmd, ephemeral(format::SERVER_ONLY))
                .await;
        }

        let hours = int_opt(cmd, "stunden")
            .map(|h| h.clamp(1, i64::from(MAX_SHARE_TTL_HOURS)))
            .unwrap_or(i64::from(self.state.config.share_ttl_hours));
        let now = now_ms();
        let expires_at = now + hours * 3600 * 1000;
        let share_id = match shares::new_share_id() {
            Ok(id) => id,
            Err(e) => {
                error!(error = %e.code(), "no random share id");
                return self.reply_cmd(ctx, cmd, ephemeral(format::ERROR)).await;
            }
        };
        lock(&self.state.shares).insert(
            share_id.clone(),
            Share {
                item_id: item.id.clone(),
                owner_id: owner.get(),
                recipient_id: recipient.get(),
                created_at: now,
                expires_at,
            },
            now,
        );

        let msg = CreateInteractionResponseMessage::new()
            .content(format::share_announcement(
                owner.get(),
                recipient.get(),
                &item.name,
                expires_at,
            ))
            .allowed_mentions(CreateAllowedMentions::new().users(vec![recipient]))
            .components(vec![CreateActionRow::Buttons(vec![CreateButton::new(
                format!("{SHARE_PREFIX}{share_id}"),
            )
            .label("Login anzeigen")
            .style(ButtonStyle::Primary)])]);
        if let Err(e) = cmd
            .create_response(&ctx.http, CreateInteractionResponse::Message(msg))
            .await
        {
            warn!(error = %e, "posting the share failed");
            return;
        }
        info!(
            owner = owner.get(),
            recipient = recipient.get(),
            hours,
            "server share created"
        );
        let confirm = CreateInteractionResponseFollowup::new()
            .content(format::share_confirm_server(
                recipient.get(),
                &item.name,
                expires_at,
            ))
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new());
        if let Err(e) = cmd.create_followup(&ctx.http, confirm).await {
            warn!(error = %e, "share confirmation failed");
        }
    }

    async fn share_dm(
        &self,
        ctx: &Context,
        cmd: &CommandInteraction,
        item: &BotItem,
        owner: UserId,
        recipient: UserId,
    ) {
        if let Err(e) = cmd.defer_ephemeral(&ctx.http).await {
            warn!(error = %e, "defer failed");
            return;
        }
        let card = format::item_card(item, &TotpView::now(&item.totp), CardFor::Recipient);
        let message = CreateMessage::new()
            .content(format::share_dm_text(owner.get(), &item.name))
            .embed(embed(&card))
            .allowed_mentions(CreateAllowedMentions::new());
        let sent = match recipient.create_dm_channel(&ctx.http).await {
            Ok(channel) => channel.send_message(&ctx.http, message).await.map(|_| ()),
            Err(e) => Err(e),
        };
        let text = match sent {
            Ok(()) => {
                info!(
                    owner = owner.get(),
                    recipient = recipient.get(),
                    "dm share sent"
                );
                format::share_confirm_dm(recipient.get(), &item.name)
            }
            Err(e) => {
                warn!(recipient = recipient.get(), error = %e, "dm share failed");
                format::DM_FAILED.to_owned()
            }
        };
        let edit = EditInteractionResponse::new()
            .content(text)
            .allowed_mentions(CreateAllowedMentions::new());
        if let Err(e) = cmd.edit_response(&ctx.http, edit).await {
            warn!(error = %e, "share confirmation failed");
        }
    }

    async fn on_autocomplete(&self, ctx: &Context, ac: &CommandInteraction) {
        let mut response = CreateAutocompleteResponse::new();
        if self.is_owner(ac.user.id) {
            if let (Some(file), Some(focused)) = (self.state.file(), ac.data.autocomplete()) {
                for item in search::search(&file.items, focused.value, search::MAX_RESULTS) {
                    if !item.id.is_empty() && item.id.len() <= 100 {
                        response =
                            response.add_string_choice(format::choice_label(item), item.id.clone());
                    }
                }
            }
        }
        if let Err(e) = ac
            .create_response(&ctx.http, CreateInteractionResponse::Autocomplete(response))
            .await
        {
            warn!(error = %e, "autocomplete failed");
        }
    }

    async fn on_component(&self, ctx: &Context, comp: &ComponentInteraction) {
        let id = comp.data.custom_id.as_str();
        // The recipient of a share is usually not an owner.
        if let Some(share_id) = id.strip_prefix(SHARE_PREFIX) {
            return self.open_share(ctx, comp, share_id).await;
        }
        if !self.is_owner(comp.user.id) {
            return self
                .reply_comp(ctx, comp, ephemeral(format::NO_ACCESS))
                .await;
        }
        let Some(file) = self.state.file() else {
            return self.reply_comp(ctx, comp, ephemeral(format::NO_FILE)).await;
        };
        let find = |item_id: &str| file.items.iter().find(|i| i.id == item_id);
        let response = if id == PICK_ID {
            let picked = match &comp.data.kind {
                ComponentInteractionDataKind::StringSelect { values } => values.first(),
                _ => None,
            };
            match picked.and_then(|v| find(v)) {
                Some(item) => owner_card_response(item),
                None => ephemeral(format::ITEM_GONE),
            }
        } else if let Some(item_id) = id.strip_prefix(HINT_PREFIX) {
            match find(item_id) {
                Some(item) => ephemeral(format::share_hint(&item.name)),
                None => ephemeral(format::ITEM_GONE),
            }
        } else {
            return;
        };
        self.reply_comp(ctx, comp, response).await
    }

    async fn open_share(&self, ctx: &Context, comp: &ComponentInteraction, share_id: &str) {
        let user = comp.user.id.get();
        let checked = lock(&self.state.shares)
            .check(share_id, user, now_ms())
            .cloned();
        let share = match checked {
            Ok(s) => s,
            Err(denied) => {
                info!(user, reason = ?denied, "share click refused");
                let text = match denied {
                    ShareDenied::NotForYou => format::NOT_FOR_YOU,
                    ShareDenied::Expired => format::SHARE_EXPIRED,
                    ShareDenied::Unknown => format::SHARE_UNKNOWN,
                };
                return self.reply_comp(ctx, comp, ephemeral(text)).await;
            }
        };
        let item = self
            .state
            .file()
            .and_then(|f| f.items.iter().find(|i| i.id == share.item_id).cloned());
        let Some(item) = item else {
            return self
                .reply_comp(ctx, comp, ephemeral(format::ITEM_GONE))
                .await;
        };
        info!(owner = share.owner_id, recipient = user, "share opened");
        let card = format::item_card(&item, &TotpView::now(&item.totp), CardFor::Recipient);
        let msg = CreateInteractionResponseMessage::new()
            .content(format!(
                "Von <@{}> geteilt, gültig bis {}.",
                share.owner_id,
                format::discord_time(share.expires_at, 'f')
            ))
            .embed(embed(&card))
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new());
        self.reply_comp(ctx, comp, CreateInteractionResponse::Message(msg))
            .await
    }
}
