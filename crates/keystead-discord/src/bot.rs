//! The Discord side: slash commands, buttons, select menus.
//!
//! Logs carry only ids, counts and error codes – never a password, TOTP
//! seed or code, note, the bot key or the token.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use keystead_core::discord::{self, BotAction, BotFile, BotItem, BotItemKind, BotRequest};
use keystead_core::generator::{self, GeneratorOptions};
use serenity::all::{
    ActionRowComponent, ActivityData, ButtonStyle, Colour, Command, CommandInteraction,
    CommandOptionType, ComponentInteraction, ComponentInteractionDataKind, Context,
    CreateActionRow, CreateAllowedMentions, CreateAutocompleteResponse, CreateButton,
    CreateCommand, CreateCommandOption, CreateEmbed, CreateEmbedFooter, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseFollowup, CreateInteractionResponseMessage,
    CreateMessage, CreateModal, CreateSelectMenu, CreateSelectMenuKind, CreateSelectMenuOption,
    EditInteractionResponse, EventHandler, GuildId, InputTextStyle, InstallationContext,
    Interaction, InteractionContext, ModalInteraction, ReactionType, Ready, ResolvedValue, UserId,
};
use tracing::{error, info, warn};

use crate::botfile::{BotSource, Refresh};
use crate::config::{Config, MAX_SHARE_TTL_HOURS};
use crate::format::{self, Card, CardFor, Tone, TotpView};
use crate::newitem::{self, Form, NewOptions};
use crate::search;
use crate::shares::{self, Share, ShareDenied, ShareStore};

const PICK_ID: &str = "ks:pick";
const SHARE_PREFIX: &str = "ks:share:";
const HINT_PREFIX: &str = "ks:hint:";
const PW_PREFIX: &str = "ks:pw:";
const TOTP_PREFIX: &str = "ks:totp:";
const NEW_PREFIX: &str = "ks:new:";
const EDIT_PREFIX: &str = "ks:edit:";
const DEL_PREFIX: &str = "ks:del:";
const LIST_MAX: usize = 25;
/// How long the options of a `/neu` wait for its form.
const PENDING_TTL_MS: i64 = 60 * 60 * 1000;
const PENDING_MAX: usize = 50;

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
    /// `/edit`: the item that is changed and the extra parts to take over.
    target: Option<(String, Vec<&'static str>)>,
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
    let item = |desc: &str| {
        CreateCommandOption::new(CommandOptionType::String, "item", desc)
            .required(true)
            .set_autocomplete(true)
    };
    let text =
        |name: &str, desc: &str| CreateCommandOption::new(CommandOptionType::String, name, desc);
    vec![
        CreateCommand::new("search")
            .description("Search your logins and notes")
            .add_option(text("query", "Name, username, website, folder or tag").required(true)),
        CreateCommand::new("show")
            .description("Show an entry (only you can see it)")
            .add_option(item("The entry")),
        CreateCommand::new("share")
            .description("Share a login with someone")
            .add_option(item("The entry you want to share"))
            .add_option(
                CreateCommandOption::new(CommandOptionType::User, "to", "Who gets it")
                    .required(true),
            )
            .add_option(
                text("how", "How it is shared")
                    .required(true)
                    .add_string_choice("In this chat", "server")
                    .add_string_choice("By DM", "dm"),
            )
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "hours",
                    "How long a share in the chat stays available (hours)",
                )
                .min_int_value(1)
                .max_int_value(u64::from(MAX_SHARE_TTL_HOURS)),
            ),
        CreateCommand::new("new")
            .description("Add a new login or note to Keystead")
            .add_option(
                text("type", "What to add (default: login)")
                    .add_string_choice("Login", "login")
                    .add_string_choice("Note", "note"),
            )
            .add_option(text("folder", "Folder (created if it doesn't exist yet)"))
            .add_option(text("tags", "Tags, separated by commas"))
            .add_option(CreateCommandOption::new(
                CommandOptionType::Boolean,
                "favorite",
                "Mark as favorite",
            ))
            .add_option(text(
                "totp",
                "Key for one-time codes (TOTP) or an otpauth:// link",
            ))
            .add_option(text(
                "sso_provider",
                "Sign-in with … (e.g. Microsoft, Google)",
            ))
            .add_option(text("sso_account", "The account you sign in with there"))
            .add_option(text("fields", "Extra fields: Name=Value; Name2=Value2"))
            .add_option(text(
                "hidden_fields",
                "Hidden fields: Name=Value; Name2=Value2",
            )),
        CreateCommand::new("generate")
            .description("Generate a strong password")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Integer,
                    "length",
                    "Number of characters (default 20)",
                )
                .min_int_value(8)
                .max_int_value(128),
            )
            .add_option(CreateCommandOption::new(
                CommandOptionType::Boolean,
                "symbols",
                "Include symbols (default: yes)",
            )),
        CreateCommand::new("edit")
            .description("Change an entry")
            .add_option(item("The entry you want to change"))
            .add_option(text(
                "folder",
                "Move it to this folder (created if missing)",
            ))
            .add_option(text("tags", "Replace its tags (separated by commas)"))
            .add_option(CreateCommandOption::new(
                CommandOptionType::Boolean,
                "favorite",
                "Mark or unmark as favorite",
            ))
            .add_option(text(
                "totp",
                "New key for one-time codes (TOTP) or an otpauth:// link",
            )),
        CreateCommand::new("delete")
            .description("Move an entry to the trash")
            .add_option(item("The entry you want to delete")),
        CreateCommand::new("import")
            .description("Import logins from a CSV or Bitwarden JSON file")
            .add_option(
                CreateCommandOption::new(
                    CommandOptionType::Attachment,
                    "file",
                    "Drop the file here (.csv or .json, 5 MB at most)",
                )
                .required(true),
            ),
        CreateCommand::new("code")
            .description("The current one-time code of an entry")
            .add_option(item("The entry")),
        CreateCommand::new("list")
            .description("Browse your entries")
            .add_option(text("folder", "Only this folder"))
            .add_option(text("tag", "Only entries with this tag"))
            .add_option(CreateCommandOption::new(
                CommandOptionType::Boolean,
                "favorites",
                "Only favorites",
            )),
        CreateCommand::new("status").description("State of the Keystead bot"),
        CreateCommand::new("help").description("What the Keystead bot can do"),
    ]
    .into_iter()
    // Usable in servers the bot is in and – added to the owner's account –
    // in every chat, DMs with other people included.
    .map(|c| {
        c.integration_types(vec![InstallationContext::Guild, InstallationContext::User])
            .contexts(vec![
                InteractionContext::Guild,
                InteractionContext::BotDm,
                InteractionContext::PrivateChannel,
            ])
    })
    .collect()
}

fn embed(card: &Card) -> CreateEmbed {
    let mut e = CreateEmbed::new()
        .title(card.title.clone())
        .colour(Colour::new(Tone::Info.colour()))
        .footer(CreateEmbedFooter::new(card.footer.clone()));
    if let Some(d) = &card.description {
        e = e.description(d.clone());
    }
    for f in &card.fields {
        e = e.field(f.name.clone(), f.value.clone(), f.inline);
    }
    e
}

/// A short answer only the user sees: a coloured line with an icon.
fn say(tone: Tone, text: impl AsRef<str>) -> CreateInteractionResponse {
    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .embed(
                CreateEmbed::new()
                    .description(format::notice(tone, text.as_ref()))
                    .colour(Colour::new(tone.colour())),
            )
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new()),
    )
}

/// A card only the user sees.
fn card_response(card: &Card, tone: Tone) -> CreateInteractionResponse {
    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .embed(embed(card).colour(Colour::new(tone.colour())))
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new()),
    )
}

/// Plain text only the user sees (a value to copy).
fn plain(content: impl Into<String>) -> CreateInteractionResponse {
    CreateInteractionResponse::Message(
        CreateInteractionResponseMessage::new()
            .content(content)
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new()),
    )
}

/// The owner's item card with its buttons: copy the password, a fresh
/// one-time code, share, open the website.
fn owner_card_response(item: &BotItem) -> CreateInteractionResponse {
    let card = format::item_card(item, &TotpView::now(&item.totp), CardFor::Owner);
    let mut msg = CreateInteractionResponseMessage::new()
        .embed(embed(&card))
        .ephemeral(true)
        .allowed_mentions(CreateAllowedMentions::new());
    let mut buttons = Vec::new();
    // A custom id holds at most 100 characters.
    let id_fits = !item.id.is_empty() && item.id.len() <= 80;
    if id_fits && !item.password.is_empty() {
        buttons.push(
            CreateButton::new(format!("{PW_PREFIX}{}", item.id))
                .label("Copy password")
                .emoji(ReactionType::Unicode("🔒".into()))
                .style(ButtonStyle::Primary),
        );
    }
    if id_fits && !item.totp.trim().is_empty() {
        buttons.push(
            CreateButton::new(format!("{TOTP_PREFIX}{}", item.id))
                .label("New code")
                .emoji(ReactionType::Unicode("⏱️".into()))
                .style(ButtonStyle::Secondary),
        );
    }
    if id_fits {
        buttons.push(
            CreateButton::new(format!("{HINT_PREFIX}{}", item.id))
                .label("Share")
                .emoji(ReactionType::Unicode("🤝".into()))
                .style(ButtonStyle::Secondary),
        );
    }
    let site = item.uris.iter().map(|u| u.trim()).find(|u| {
        (u.starts_with("https://") || u.starts_with("http://"))
            && u.len() <= 512
            && !u.chars().any(char::is_whitespace)
    });
    if let Some(url) = site {
        buttons.push(CreateButton::new_link(url).label("Open website"));
    }
    if !buttons.is_empty() {
        msg = msg.components(vec![CreateActionRow::Buttons(buttons)]);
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
        ctx.set_activity(Some(ActivityData::custom("/search · /new · /help")));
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
            return self
                .reply_cmd(ctx, cmd, say(Tone::Error, format::NO_ACCESS))
                .await;
        }
        let file = self.state.file();
        // These work without a bot file.
        match cmd.data.name.as_str() {
            "status" => {
                let active = lock(&self.state.shares).active(now_ms());
                let card = format::status_card(file.as_deref(), active, self.state.waiting());
                return self
                    .reply_cmd(ctx, cmd, card_response(&card, Tone::Info))
                    .await;
            }
            "help" => {
                return self
                    .reply_cmd(ctx, cmd, card_response(&format::help_card(), Tone::Info))
                    .await;
            }
            "new" => return self.cmd_new(ctx, cmd).await,
            "generate" => return self.cmd_generate(ctx, cmd).await,
            _ => {}
        }
        let Some(file) = file else {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::NO_FILE))
                .await;
        };
        let picked = || search::resolve(&file.items, str_opt(cmd, "item").unwrap_or(""));
        match cmd.data.name.as_str() {
            "import" => self.cmd_import(ctx, cmd).await,
            "list" => self.cmd_list(ctx, cmd, &file).await,
            "edit" => match picked() {
                Some(item) => self.cmd_edit(ctx, cmd, item).await,
                None => {
                    self.reply_cmd(ctx, cmd, say(Tone::Warn, format::NOT_FOUND))
                        .await
                }
            },
            "delete" => {
                let r = match picked() {
                    Some(item) if !item.id.is_empty() && item.id.len() <= 80 => {
                        CreateInteractionResponse::Message(
                            CreateInteractionResponseMessage::new()
                                .embed(
                                    CreateEmbed::new()
                                        .description(format::notice(
                                            Tone::Warn,
                                            &format::delete_confirm(&item.name),
                                        ))
                                        .colour(Colour::new(Tone::Warn.colour())),
                                )
                                .components(vec![CreateActionRow::Buttons(vec![
                                    CreateButton::new(format!("{DEL_PREFIX}{}", item.id))
                                        .label("Move to trash")
                                        .style(ButtonStyle::Danger),
                                ])])
                                .ephemeral(true)
                                .allowed_mentions(CreateAllowedMentions::new()),
                        )
                    }
                    _ => say(Tone::Warn, format::NOT_FOUND),
                };
                self.reply_cmd(ctx, cmd, r).await
            }
            "code" => {
                let r = match picked().map(|item| TotpView::now(&item.totp)) {
                    Some(TotpView::Code(code)) => plain(format!(
                        "{}expires in {} s",
                        format::copy_block(&code.code),
                        code.remaining
                    )),
                    Some(_) => say(Tone::Info, format::NO_TOTP),
                    None => say(Tone::Warn, format::NOT_FOUND),
                };
                self.reply_cmd(ctx, cmd, r).await
            }
            "search" => self.cmd_search(ctx, cmd, &file).await,
            "show" => {
                let r = match search::resolve(&file.items, str_opt(cmd, "item").unwrap_or("")) {
                    Some(item) => owner_card_response(item),
                    None => say(Tone::Warn, format::NOT_FOUND),
                };
                self.reply_cmd(ctx, cmd, r).await
            }
            "share" => self.cmd_share(ctx, cmd, &file).await,
            _ => {}
        }
    }

    /// `/generate`: a fresh password, shown only to the owner.
    async fn cmd_generate(&self, ctx: &Context, cmd: &CommandInteraction) {
        let symbols = bool_opt(cmd, "symbols").unwrap_or(true);
        let options = GeneratorOptions {
            length: int_opt(cmd, "length").map_or(20, |l| l.clamp(8, 128) as u32),
            symbols,
            min_symbols: u32::from(symbols),
            ..Default::default()
        };
        let r = match generator::generate(&options) {
            Ok(password) => plain(format::generated_text(&password)),
            Err(e) => {
                error!(error = %e.code(), "generating a password failed");
                say(Tone::Error, format::ERROR)
            }
        };
        self.reply_cmd(ctx, cmd, r).await
    }

    /// `/new`: keeps the options and opens the form for the rest.
    async fn cmd_new(&self, ctx: &Context, cmd: &CommandInteraction) {
        let opt = |name: &str| str_opt(cmd, name).unwrap_or("").to_owned();
        let kind = if str_opt(cmd, "type") == Some("note") {
            BotItemKind::Note
        } else {
            BotItemKind::Login
        };
        let options = NewOptions {
            kind,
            folder: opt("folder"),
            tags: opt("tags"),
            favorite: bool_opt(cmd, "favorite").unwrap_or(false),
            totp: opt("totp"),
            sso_provider: opt("sso_provider"),
            sso_account: opt("sso_account"),
            fields: opt("fields"),
            hidden_fields: opt("hidden_fields"),
        };
        self.open_form(ctx, cmd, options, None).await
    }

    /// `/edit`: the form comes filled with the entry as it is.
    async fn cmd_edit(&self, ctx: &Context, cmd: &CommandInteraction, item: &BotItem) {
        let uris = item.uris.join(" ");
        let fits = item.id.len() <= 80
            && format::utf16_len(&item.name) <= 200
            && format::utf16_len(&item.username) <= 500
            && format::utf16_len(&item.password) <= 1000
            && format::utf16_len(&uris) <= 1000
            && format::utf16_len(&item.notes) <= 4000;
        if !fits {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::EDIT_TOO_LONG))
                .await;
        }
        let mut extra = Vec::new();
        let opt = |name: &str| str_opt(cmd, name).unwrap_or("").to_owned();
        let mut options = NewOptions {
            kind: item.kind,
            ..Default::default()
        };
        if !opt("folder").trim().is_empty() {
            options.folder = opt("folder");
            extra.push("folder");
        }
        if str_opt(cmd, "tags").is_some() {
            options.tags = opt("tags");
            extra.push("tags");
        }
        if let Some(favorite) = bool_opt(cmd, "favorite") {
            options.favorite = favorite;
            extra.push("favorite");
        }
        if !opt("totp").trim().is_empty() && item.kind == BotItemKind::Login {
            options.totp = opt("totp");
            extra.push("totp");
        }
        let current = Form {
            name: item.name.clone(),
            username: item.username.clone(),
            password: item.password.clone(),
            uris,
            notes: item.notes.clone(),
        };
        self.open_form(ctx, cmd, options, Some((item.id.clone(), extra, current)))
            .await
    }

    /// Keeps the command's options and opens the form: empty for a new
    /// item, filled for a change.
    async fn open_form(
        &self,
        ctx: &Context,
        cmd: &CommandInteraction,
        options: NewOptions,
        edit: Option<(String, Vec<&'static str>, Form)>,
    ) {
        let kind = options.kind;
        let token = match shares::new_share_id() {
            Ok(id) => id,
            Err(e) => {
                error!(error = %e.code(), "no random form id");
                return self
                    .reply_cmd(ctx, cmd, say(Tone::Error, format::ERROR))
                    .await;
            }
        };
        let (target, current) = match edit {
            Some((id, extra, form)) => (Some((id, extra)), Some(form)),
            None => (None, None),
        };
        let editing = target.is_some();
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
                target,
                created_at: now,
            });
        }
        let current = current.unwrap_or_default();
        let input = |style, label: &str, id: &str, required: bool, max: u16, value: &str| {
            let mut input = CreateInputText::new(style, label, id)
                .required(required)
                .max_length(max);
            if !value.is_empty() {
                input = input.value(value);
            }
            CreateActionRow::InputText(input)
        };
        let short = InputTextStyle::Short;
        let long = InputTextStyle::Paragraph;
        let mut rows = vec![input(
            short,
            "Name",
            newitem::F_NAME,
            true,
            200,
            &current.name,
        )];
        let title = if kind == BotItemKind::Login {
            rows.push(input(
                short,
                "Username",
                newitem::F_USERNAME,
                false,
                500,
                &current.username,
            ));
            rows.push(input(
                short,
                "Password",
                newitem::F_PASSWORD,
                false,
                1000,
                &current.password,
            ));
            rows.push(input(
                short,
                "Website(s), separated by spaces",
                newitem::F_URIS,
                false,
                1000,
                &current.uris,
            ));
            rows.push(input(
                long,
                "Notes",
                newitem::F_NOTES,
                false,
                4000,
                &current.notes,
            ));
            if editing {
                "Edit login"
            } else {
                "New login"
            }
        } else {
            rows.push(input(
                long,
                "Note",
                newitem::F_NOTES,
                !editing,
                4000,
                &current.notes,
            ));
            if editing {
                "Edit note"
            } else {
                "New note"
            }
        };
        let prefix = if editing { EDIT_PREFIX } else { NEW_PREFIX };
        let modal = CreateModal::new(format!("{prefix}{token}"), title).components(rows);
        self.reply_cmd(ctx, cmd, CreateInteractionResponse::Modal(modal))
            .await
    }

    /// Seals `request` into the inbox the desktop app takes over.
    fn queue(&self, request: &BotRequest) -> bool {
        match discord::write_bot_request(&self.state.config.inbox, &self.state.config.key, request)
        {
            Ok(_) => {
                info!(action = ?request.action, "request put into the inbox");
                true
            }
            Err(e) => {
                warn!(error = %e.code(), "writing a request into the inbox failed");
                false
            }
        }
    }

    /// `/import`: the uploaded file goes into the inbox as it is.
    async fn cmd_import(&self, ctx: &Context, cmd: &CommandInteraction) {
        let file = cmd.data.options().into_iter().find_map(|o| match o.value {
            ResolvedValue::Attachment(a) if o.name == "file" => Some(a.clone()),
            _ => None,
        });
        let Some(file) = file else {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Error, format::ERROR))
                .await;
        };
        let lower = file.filename.to_lowercase();
        let format = if lower.ends_with(".csv") {
            "csv"
        } else if lower.ends_with(".json") {
            "bitwarden_json"
        } else {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::IMPORT_BAD_TYPE))
                .await;
        };
        if file.size as usize > discord::BOT_IMPORT_MAX_BYTES {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::IMPORT_TOO_LARGE))
                .await;
        }
        if let Err(e) = cmd.defer_ephemeral(&ctx.http).await {
            warn!(error = %e, "defer failed");
            return;
        }
        let (tone, text) = match file.download().await {
            Ok(bytes) if bytes.len() <= discord::BOT_IMPORT_MAX_BYTES => {
                let size = bytes.len();
                // UTF-8 (with or without BOM); anything else is read as
                // well as it can be.
                let text = String::from_utf8_lossy(&bytes)
                    .trim_start_matches('\u{feff}')
                    .to_owned();
                let request = discord::new_import_request(format, &file.filename, text, now_ms());
                if self.queue(&request) {
                    (Tone::Ok, format::import_queued(&file.filename, size))
                } else {
                    (Tone::Error, format::QUEUE_FAILED.to_owned())
                }
            }
            Ok(_) => (Tone::Warn, format::IMPORT_TOO_LARGE.to_owned()),
            Err(e) => {
                warn!(error = %e, "fetching the import file failed");
                (Tone::Error, format::IMPORT_FAILED.to_owned())
            }
        };
        let edit = EditInteractionResponse::new()
            .embed(
                CreateEmbed::new()
                    .description(format::notice(tone, &text))
                    .colour(Colour::new(tone.colour())),
            )
            .allowed_mentions(CreateAllowedMentions::new());
        if let Err(e) = cmd.edit_response(&ctx.http, edit).await {
            warn!(error = %e, "import answer failed");
        }
    }

    /// `/list`: entries by folder, tag or favorites, by name.
    async fn cmd_list(&self, ctx: &Context, cmd: &CommandInteraction, file: &BotFile) {
        let folder = str_opt(cmd, "folder").unwrap_or("").trim().to_lowercase();
        let tag = str_opt(cmd, "tag").unwrap_or("").trim().to_lowercase();
        let favorites = bool_opt(cmd, "favorites").unwrap_or(false);
        let mut items: Vec<&BotItem> = file
            .items
            .iter()
            .filter(|i| !i.id.is_empty() && i.id.len() <= 100)
            .filter(|i| folder.is_empty() || i.folder.trim().to_lowercase() == folder)
            .filter(|i| tag.is_empty() || i.tags.iter().any(|t| t.trim().to_lowercase() == tag))
            .filter(|i| !favorites || i.favorite)
            .collect();
        if items.is_empty() {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Info, format::NOTHING_LISTED))
                .await;
        }
        items.sort_by_key(|i| i.name.to_lowercase());
        let total = items.len();
        items.truncate(LIST_MAX);
        let options: Vec<CreateSelectMenuOption> = items
            .iter()
            .map(|i| {
                CreateSelectMenuOption::new(format::item_label(i), i.id.clone())
                    .description(format::item_hint(i))
                    .emoji(ReactionType::Unicode(
                        match i.kind {
                            BotItemKind::Login => "🔑",
                            BotItemKind::Note => "📝",
                        }
                        .into(),
                    ))
            })
            .collect();
        let menu = CreateSelectMenu::new(PICK_ID, CreateSelectMenuKind::String { options })
            .placeholder("Pick an entry …");
        let msg = CreateInteractionResponseMessage::new()
            .embed(
                CreateEmbed::new()
                    .description(format::list_header(items.len(), total))
                    .colour(Colour::new(Tone::Info.colour())),
            )
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new())
            .components(vec![CreateActionRow::SelectMenu(menu)]);
        self.reply_cmd(ctx, cmd, CreateInteractionResponse::Message(msg))
            .await
    }

    /// The form of `/new` was sent: the item goes into the inbox.
    async fn on_modal(&self, ctx: &Context, modal: &ModalInteraction) {
        let id = modal.data.custom_id.as_str();
        let (token, editing) = match (id.strip_prefix(NEW_PREFIX), id.strip_prefix(EDIT_PREFIX)) {
            (Some(token), _) => (token, false),
            (_, Some(token)) => (token, true),
            _ => return,
        };
        let user = modal.user.id.get();
        let response = if !self.is_owner(modal.user.id) {
            say(Tone::Error, format::NO_ACCESS)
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
            let target = pending.as_ref().and_then(|p| p.target.clone());
            let options = pending.map(|p| p.options).unwrap_or_else(|| NewOptions {
                kind: if is_login {
                    BotItemKind::Login
                } else {
                    BotItemKind::Note
                },
                ..Default::default()
            });
            match (newitem::build(&options, &form), editing, target) {
                // The form of an edit the bot no longer knows.
                (_, true, None) => say(Tone::Warn, format::FORM_EXPIRED),
                (None, _, _) => say(Tone::Warn, format::NEW_NO_NAME),
                (Some(mut item), true, Some((item_id, extra))) => {
                    item.id = item_id;
                    let mut set: Vec<&str> = if options.kind == BotItemKind::Login {
                        vec!["name", "username", "password", "uris", "notes"]
                    } else {
                        vec!["name", "notes"]
                    };
                    set.extend(extra);
                    let name = item.name.clone();
                    let request =
                        discord::new_action_request(BotAction::Update, item, &set, now_ms());
                    if self.queue(&request) {
                        say(Tone::Ok, format::edit_queued(&name))
                    } else {
                        say(Tone::Error, format::QUEUE_FAILED)
                    }
                }
                (Some(item), _, _) => {
                    let request = discord::new_request(item, now_ms());
                    if self.queue(&request) {
                        info!(user, kind = ?options.kind, "new item put into the inbox");
                        let mut card = format::new_item_card(&request.item);
                        if options_lost {
                            card.description = Some(format!(
                                "{}\n\n{}",
                                card.description.unwrap_or_default(),
                                format::notice(Tone::Warn, format::NEW_OPTIONS_LOST)
                            ));
                        }
                        card_response(&card, Tone::Ok)
                    } else {
                        say(Tone::Error, format::NEW_FAILED)
                    }
                }
            }
        };
        if let Err(e) = modal.create_response(&ctx.http, response).await {
            warn!(error = %e, "answer to the form failed");
        }
    }

    async fn cmd_search(&self, ctx: &Context, cmd: &CommandInteraction, file: &BotFile) {
        let query = str_opt(cmd, "query").unwrap_or("");
        let total = search::search(&file.items, query, usize::MAX).len();
        let hits = search::search(&file.items, query, search::MAX_RESULTS);
        let header = format::search_header(query, hits.len(), total);
        if hits.is_empty() {
            return self.reply_cmd(ctx, cmd, say(Tone::Info, header)).await;
        }
        let options: Vec<CreateSelectMenuOption> = hits
            .iter()
            .filter(|i| !i.id.is_empty() && i.id.len() <= 100)
            .map(|i| {
                CreateSelectMenuOption::new(format::item_label(i), i.id.clone())
                    .description(format::item_hint(i))
                    .emoji(ReactionType::Unicode(
                        match i.kind {
                            BotItemKind::Login => "🔑",
                            BotItemKind::Note => "📝",
                        }
                        .into(),
                    ))
            })
            .collect();
        if options.is_empty() {
            return self.reply_cmd(ctx, cmd, say(Tone::Info, header)).await;
        }
        let menu = CreateSelectMenu::new(PICK_ID, CreateSelectMenuKind::String { options })
            .placeholder("Pick an entry …");
        let msg = CreateInteractionResponseMessage::new()
            .embed(
                CreateEmbed::new()
                    .description(header)
                    .colour(Colour::new(Tone::Info.colour())),
            )
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new())
            .components(vec![CreateActionRow::SelectMenu(menu)]);
        self.reply_cmd(ctx, cmd, CreateInteractionResponse::Message(msg))
            .await
    }

    async fn cmd_share(&self, ctx: &Context, cmd: &CommandInteraction, file: &BotFile) {
        let Some(item) = search::resolve(&file.items, str_opt(cmd, "item").unwrap_or("")) else {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::NOT_FOUND))
                .await;
        };
        let recipient = cmd.data.options().into_iter().find_map(|o| match o.value {
            ResolvedValue::User(u, _) if o.name == "to" => Some((u.id, u.bot)),
            _ => None,
        });
        let Some((recipient, is_bot)) = recipient else {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Error, format::ERROR))
                .await;
        };
        if is_bot {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::NO_BOTS))
                .await;
        }
        let owner = cmd.user.id;
        if str_opt(cmd, "how") == Some("dm") {
            return self.share_dm(ctx, cmd, item, owner, recipient).await;
        }
        // In the bot's own DM nobody else could see the share.
        if cmd.context == Some(InteractionContext::BotDm) {
            return self
                .reply_cmd(ctx, cmd, say(Tone::Warn, format::SERVER_ONLY))
                .await;
        }

        let hours = int_opt(cmd, "hours")
            .map(|h| h.clamp(1, i64::from(MAX_SHARE_TTL_HOURS)))
            .unwrap_or(i64::from(self.state.config.share_ttl_hours));
        let now = now_ms();
        let expires_at = now + hours * 3600 * 1000;
        let share_id = match shares::new_share_id() {
            Ok(id) => id,
            Err(e) => {
                error!(error = %e.code(), "no random share id");
                return self
                    .reply_cmd(ctx, cmd, say(Tone::Error, format::ERROR))
                    .await;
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
            .label("Show login")
            .emoji(ReactionType::Unicode("🔑".into()))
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
            .content(format::notice(
                Tone::Ok,
                &format::share_confirm_server(recipient.get(), &item.name, expires_at),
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
                format::notice(
                    Tone::Ok,
                    &format::share_confirm_dm(recipient.get(), &item.name),
                )
            }
            Err(e) => {
                warn!(recipient = recipient.get(), error = %e, "dm share failed");
                format::notice(Tone::Warn, format::DM_FAILED)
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
                .reply_comp(ctx, comp, say(Tone::Error, format::NO_ACCESS))
                .await;
        }
        let Some(file) = self.state.file() else {
            return self
                .reply_comp(ctx, comp, say(Tone::Warn, format::NO_FILE))
                .await;
        };
        let find = |item_id: &str| file.items.iter().find(|i| i.id == item_id);
        let response = if id == PICK_ID {
            let picked = match &comp.data.kind {
                ComponentInteractionDataKind::StringSelect { values } => values.first(),
                _ => None,
            };
            match picked.and_then(|v| find(v)) {
                Some(item) => owner_card_response(item),
                None => say(Tone::Warn, format::ITEM_GONE),
            }
        } else if let Some(item_id) = id.strip_prefix(HINT_PREFIX) {
            match find(item_id) {
                Some(item) => say(Tone::Info, format::share_hint(&item.name)),
                None => say(Tone::Warn, format::ITEM_GONE),
            }
        } else if let Some(item_id) = id.strip_prefix(DEL_PREFIX) {
            match find(item_id) {
                Some(item) => {
                    let request = discord::new_action_request(
                        BotAction::Trash,
                        BotItem {
                            id: item.id.clone(),
                            ..Default::default()
                        },
                        &[],
                        now_ms(),
                    );
                    if self.queue(&request) {
                        say(Tone::Ok, format::delete_queued(&item.name))
                    } else {
                        say(Tone::Error, format::QUEUE_FAILED)
                    }
                }
                None => say(Tone::Warn, format::ITEM_GONE),
            }
        } else if let Some(item_id) = id.strip_prefix(PW_PREFIX) {
            match find(item_id) {
                Some(item) if !item.password.is_empty() => {
                    plain(format::copy_block(&item.password))
                }
                Some(_) => say(Tone::Info, format::NO_PASSWORD),
                None => say(Tone::Warn, format::ITEM_GONE),
            }
        } else if let Some(item_id) = id.strip_prefix(TOTP_PREFIX) {
            match find(item_id).map(|item| TotpView::now(&item.totp)) {
                Some(TotpView::Code(code)) => plain(format!(
                    "{}expires in {} s",
                    format::copy_block(&code.code),
                    code.remaining
                )),
                Some(_) => say(Tone::Info, format::NO_TOTP),
                None => say(Tone::Warn, format::ITEM_GONE),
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
                return self.reply_comp(ctx, comp, say(Tone::Warn, text)).await;
            }
        };
        let item = self
            .state
            .file()
            .and_then(|f| f.items.iter().find(|i| i.id == share.item_id).cloned());
        let Some(item) = item else {
            return self
                .reply_comp(ctx, comp, say(Tone::Warn, format::ITEM_GONE))
                .await;
        };
        info!(owner = share.owner_id, recipient = user, "share opened");
        let card = format::item_card(&item, &TotpView::now(&item.totp), CardFor::Recipient);
        let msg = CreateInteractionResponseMessage::new()
            .content(format::share_opened(share.owner_id, share.expires_at))
            .embed(embed(&card))
            .ephemeral(true)
            .allowed_mentions(CreateAllowedMentions::new());
        self.reply_comp(ctx, comp, CreateInteractionResponse::Message(msg))
            .await
    }
}
