/*
 * Keystead – "Sign in with Google / Apple / Microsoft …" (single sign-on).
 *
 * The providers Keystead knows (name, brand colour, logo), and the detection
 * of a click on a page's "Sign in with …" button: the content script reports
 * it, the service worker then offers to save the site as a single sign-on
 * login (no password – the provider signs the user in).
 *
 * Classic script (content scripts cannot be ES modules): defines
 * `globalThis.KeysteadSso`. The popup loads it with a side-effect import.
 * The detection helpers are pure (strings and plain DOM reads), so
 * extension/tests can run them on the small fake DOM.
 *
 * Logos: Simple Icons (CC0), Microsoft drawn by hand. The list mirrors
 * `SSO_PROVIDERS` in apps/desktop/src/lib/sso.ts.
 */
(() => {
  "use strict";

  /**
   * `paths`: [d, colour] on a 24×24 view box; colour null = the text colour
   * (black logos that must stay visible in dark mode).
   */
  const PROVIDERS = Object.freeze([
    {
      name: "Google",
      color: "#4285F4",
      word: /\bgoogle\b/,
      paths: [
        [
          "M12.48 10.92v3.28h7.84c-.24 1.84-.853 3.187-1.787 4.133-1.147 1.147-2.933 2.4-6.053 2.4-4.827 0-8.6-3.893-8.6-8.72s3.773-8.72 8.6-8.72c2.6 0 4.507 1.027 5.907 2.347l2.307-2.307C18.747 1.44 16.133 0 12.48 0 5.867 0 .307 5.387.307 12s5.56 12 12.173 12c3.573 0 6.267-1.173 8.373-3.36 2.16-2.16 2.84-5.213 2.84-7.667 0-.76-.053-1.467-.173-2.053H12.48z",
          "#4285F4",
        ],
      ],
      hosts: [/^accounts\.google\.com$/],
      sites: ["google.com"],
    },
    {
      name: "Apple",
      color: null,
      word: /\bapple(\s*id)?\b/,
      paths: [
        [
          "M12.152 6.896c-.948 0-2.415-1.078-3.96-1.04-2.04.027-3.91 1.183-4.961 3.014-2.117 3.675-.546 9.103 1.519 12.09 1.013 1.454 2.208 3.09 3.792 3.039 1.52-.065 2.09-.987 3.935-.987 1.831 0 2.35.987 3.96.948 1.637-.026 2.676-1.48 3.676-2.948 1.156-1.688 1.636-3.325 1.662-3.415-.039-.013-3.182-1.221-3.22-4.857-.026-3.04 2.48-4.494 2.597-4.559-1.429-2.09-3.623-2.324-4.39-2.376-2-.156-3.675 1.09-4.61 1.09zM15.53 3.83c.843-1.012 1.4-2.427 1.245-3.83-1.207.052-2.662.805-3.532 1.818-.78.896-1.454 2.338-1.273 3.714 1.338.104 2.715-.688 3.559-1.701",
          null,
        ],
      ],
      hosts: [/^appleid\.apple\.com$/],
      sites: ["apple.com", "icloud.com"],
    },
    {
      name: "Microsoft",
      color: "#00A4EF",
      word: /\b(microsoft|outlook|hotmail|office\s*365|azure\s*ad|entra(\s*id)?)\b/,
      paths: [
        ["M0 0h11.377v11.372H0z", "#F25022"],
        ["M12.623 0H24v11.372H12.623z", "#7FBA00"],
        ["M0 12.628h11.377V24H0z", "#00A4EF"],
        ["M12.623 12.628H24V24H12.623z", "#FFB900"],
      ],
      hosts: [/^login\.microsoftonline\.com$/, /^login\.live\.com$/, /^login\.microsoft\.com$/, /^login\.windows\.net$/],
      sites: ["microsoft.com", "live.com", "microsoftonline.com", "office.com"],
    },
    {
      name: "Facebook",
      color: "#0866FF",
      word: /\bfacebook\b/,
      paths: [
        [
          "M9.101 23.691v-7.98H6.627v-3.667h2.474v-1.58c0-4.085 1.848-5.978 5.858-5.978.401 0 .955.042 1.468.103a8.68 8.68 0 0 1 1.141.195v3.325a8.623 8.623 0 0 0-.653-.036 26.805 26.805 0 0 0-.733-.009c-.707 0-1.259.096-1.675.309a1.686 1.686 0 0 0-.679.622c-.258.42-.374.995-.374 1.752v1.297h3.919l-.386 2.103-.287 1.564h-3.246v8.245C19.396 23.238 24 18.179 24 12.044c0-6.627-5.373-12-12-12s-12 5.373-12 12c0 5.628 3.874 10.35 9.101 11.647Z",
          "#0866FF",
        ],
      ],
      hosts: [/^(www\.|m\.|web\.)?facebook\.com$/],
      paths_oauth: /\/dialog\/oauth/,
      sites: ["facebook.com"],
    },
    {
      name: "GitHub",
      color: null,
      word: /\bgithub\b/,
      paths: [
        [
          "M12 .297c-6.63 0-12 5.373-12 12 0 5.303 3.438 9.8 8.205 11.385.6.113.82-.258.82-.577 0-.285-.01-1.04-.015-2.04-3.338.724-4.042-1.61-4.042-1.61C4.422 18.07 3.633 17.7 3.633 17.7c-1.087-.744.084-.729.084-.729 1.205.084 1.838 1.236 1.838 1.236 1.07 1.835 2.809 1.305 3.495.998.108-.776.417-1.305.76-1.605-2.665-.3-5.466-1.332-5.466-5.93 0-1.31.465-2.38 1.235-3.22-.135-.303-.54-1.523.105-3.176 0 0 1.005-.322 3.3 1.23.96-.267 1.98-.399 3-.405 1.02.006 2.04.138 3 .405 2.28-1.552 3.285-1.23 3.285-1.23.645 1.653.24 2.873.12 3.176.765.84 1.23 1.91 1.23 3.22 0 4.61-2.805 5.625-5.475 5.92.42.36.81 1.096.81 2.22 0 1.606-.015 2.896-.015 3.286 0 .315.21.69.825.57C20.565 22.092 24 17.592 24 12.297c0-6.627-5.373-12-12-12",
          null,
        ],
      ],
      hosts: [/^github\.com$/],
      paths_oauth: /^\/login\/oauth\//,
      sites: ["github.com"],
    },
    {
      name: "X",
      color: null,
      // A bare "x" is everywhere ("×" close buttons): only "with X" / "Twitter".
      word: /\btwitter\b|\b(with|mit|avec|con|com)\s+x\b|^x$/,
      paths: [
        [
          "M14.234 10.162 22.977 0h-2.072l-7.591 8.824L7.251 0H.258l9.168 13.343L.258 24H2.33l8.016-9.318L16.749 24h6.993zm-2.837 3.299-.929-1.329L3.076 1.56h3.182l5.965 8.532.929 1.329 7.754 11.09h-3.182z",
          null,
        ],
      ],
      hosts: [/^(api\.)?(twitter|x)\.com$/],
      paths_oauth: /^\/(i\/)?oauth2?\/|^\/oauth\//,
      sites: ["x.com", "twitter.com"],
      slug: "twitter",
    },
    {
      name: "Discord",
      color: "#5865F2",
      word: /\bdiscord\b/,
      paths: [
        [
          "M20.317 4.3698a19.7913 19.7913 0 00-4.8851-1.5152.0741.0741 0 00-.0785.0371c-.211.3753-.4447.8648-.6083 1.2495-1.8447-.2762-3.68-.2762-5.4868 0-.1636-.3933-.4058-.8742-.6177-1.2495a.077.077 0 00-.0785-.037 19.7363 19.7363 0 00-4.8852 1.515.0699.0699 0 00-.0321.0277C.5334 9.0458-.319 13.5799.0992 18.0578a.0824.0824 0 00.0312.0561c2.0528 1.5076 4.0413 2.4228 5.9929 3.0294a.0777.0777 0 00.0842-.0276c.4616-.6304.8731-1.2952 1.226-1.9942a.076.076 0 00-.0416-.1057c-.6528-.2476-1.2743-.5495-1.8722-.8923a.077.077 0 01-.0076-.1277c.1258-.0943.2517-.1923.3718-.2914a.0743.0743 0 01.0776-.0105c3.9278 1.7933 8.18 1.7933 12.0614 0a.0739.0739 0 01.0785.0095c.1202.099.246.1981.3728.2924a.077.077 0 01-.0066.1276 12.2986 12.2986 0 01-1.873.8914.0766.0766 0 00-.0407.1067c.3604.698.7719 1.3628 1.225 1.9932a.076.076 0 00.0842.0286c1.961-.6067 3.9495-1.5219 6.0023-3.0294a.077.077 0 00.0313-.0552c.5004-5.177-.8382-9.6739-3.5485-13.6604a.061.061 0 00-.0312-.0286zM8.02 15.3312c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9555-2.4189 2.157-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.9555 2.4189-2.1569 2.4189zm7.9748 0c-1.1825 0-2.1569-1.0857-2.1569-2.419 0-1.3332.9554-2.4189 2.1569-2.4189 1.2108 0 2.1757 1.0952 2.1568 2.419 0 1.3332-.946 2.4189-2.1568 2.4189Z",
          "#5865F2",
        ],
      ],
      hosts: [/^(discord|discordapp)\.com$/],
      paths_oauth: /^\/(api\/)?oauth2\//,
      sites: ["discord.com", "discordapp.com"],
    },
    {
      name: "Amazon",
      color: "#FF9900",
      word: /\bamazon\b/,
      paths: [
        [
          "M.045 18.02c.072-.116.187-.124.348-.022 3.636 2.11 7.594 3.166 11.87 3.166 2.852 0 5.668-.533 8.447-1.595l.315-.14c.138-.06.234-.1.293-.13.226-.088.39-.046.525.13.12.174.09.336-.12.48-.256.19-.6.41-1.006.654-1.244.743-2.64 1.316-4.185 1.726a17.617 17.617 0 01-10.951-.577 17.88 17.88 0 01-5.43-3.35c-.1-.074-.151-.15-.151-.22 0-.047.021-.09.051-.13zm6.565-6.218c0-1.005.247-1.863.743-2.577.495-.71 1.17-1.25 2.04-1.615.796-.335 1.756-.575 2.912-.72.39-.046 1.033-.103 1.92-.174v-.37c0-.93-.105-1.558-.3-1.875-.302-.43-.78-.65-1.44-.65h-.182c-.48.046-.896.196-1.246.46-.35.27-.575.63-.675 1.096-.06.3-.206.465-.435.51l-2.52-.315c-.248-.06-.372-.18-.372-.39 0-.046.007-.09.022-.15.247-1.29.855-2.25 1.82-2.88.976-.616 2.1-.975 3.39-1.05h.54c1.65 0 2.957.434 3.888 1.29.135.15.27.3.405.48.12.165.224.314.283.45.075.134.15.33.195.57.06.254.105.42.135.51.03.104.062.3.076.615.01.313.02.493.02.553v5.28c0 .376.06.72.165 1.036.105.313.21.54.315.674l.51.674c.09.136.136.256.136.36 0 .12-.06.226-.18.314-1.2 1.05-1.86 1.62-1.963 1.71-.165.135-.375.15-.63.045a6.062 6.062 0 01-.526-.496l-.31-.347a9.391 9.391 0 01-.317-.42l-.3-.435c-.81.886-1.603 1.44-2.4 1.665-.494.15-1.093.227-1.83.227-1.11 0-2.04-.343-2.76-1.034-.72-.69-1.08-1.665-1.08-2.94l-.05-.076zm3.753-.438c0 .566.14 1.02.425 1.364.285.34.675.512 1.155.512.045 0 .106-.007.195-.02.09-.016.134-.023.166-.023.614-.16 1.08-.553 1.424-1.178.165-.28.285-.58.36-.91.09-.32.12-.59.135-.8.015-.195.015-.54.015-1.005v-.54c-.84 0-1.484.06-1.92.18-1.275.36-1.92 1.17-1.92 2.43l-.035-.02zm9.162 7.027c.03-.06.075-.11.132-.17.362-.243.714-.41 1.05-.5a8.094 8.094 0 011.612-.24c.14-.012.28 0 .41.03.65.06 1.05.168 1.172.33.063.09.099.228.099.39v.15c0 .51-.149 1.11-.424 1.8-.278.69-.664 1.248-1.156 1.68-.073.06-.14.09-.197.09-.03 0-.06 0-.09-.012-.09-.044-.107-.12-.064-.24.54-1.26.806-2.143.806-2.64 0-.15-.03-.27-.087-.344-.145-.166-.55-.257-1.224-.257-.243 0-.533.016-.87.046-.363.045-.7.09-1 .135-.09 0-.148-.014-.18-.044-.03-.03-.036-.047-.02-.077 0-.017.006-.03.02-.063v-.06z",
          "#FF9900",
        ],
      ],
      hosts: [/^(www\.)?amazon\.[a-z.]+$/, /^na\.account\.amazon\.com$/],
      paths_oauth: /^\/ap\/oa\b/,
      sites: ["amazon.com"],
    },
    {
      name: "LinkedIn",
      color: "#0A66C2",
      word: /\blinked\s*in\b/,
      paths: [
        [
          "M20.447 20.452h-3.554v-5.569c0-1.328-.027-3.037-1.852-3.037-1.853 0-2.136 1.445-2.136 2.939v5.667H9.351V9h3.414v1.561h.046c.477-.9 1.637-1.85 3.37-1.85 3.601 0 4.267 2.37 4.267 5.455v6.286zM5.337 7.433c-1.144 0-2.063-.926-2.063-2.065 0-1.138.92-2.063 2.063-2.063 1.14 0 2.064.925 2.064 2.063 0 1.139-.925 2.065-2.064 2.065zm1.782 13.019H3.555V9h3.564v11.452zM22.225 0H1.771C.792 0 0 .774 0 1.729v20.542C0 23.227.792 24 1.771 24h20.451C23.2 24 24 23.227 24 22.271V1.729C24 .774 23.2 0 22.222 0h.003z",
          "#0A66C2",
        ],
      ],
      hosts: [/^(www\.)?linkedin\.com$/],
      paths_oauth: /^\/oauth\//,
      sites: ["linkedin.com"],
    },
    {
      name: "Okta",
      color: "#007DC1",
      word: /\bokta\b/,
      paths: [["M12 0C5.389 0 0 5.35 0 12s5.35 12 12 12 12-5.35 12-12S18.611 0 12 0zm0 18c-3.325 0-6-2.675-6-6s2.675-6 6-6 6 2.675 6 6-2.675 6-6 6z", "#007DC1"]],
      hosts: [/\.okta(preview)?\.com$/],
      sites: ["okta.com"],
    },
    {
      // Usually the site's own login service, not a "Sign in with" button:
      // offered in the editors, never detected.
      name: "Auth0",
      color: "#EB5424",
      word: null,
      paths: [
        [
          "M21.98 7.448L19.62 0H4.347L2.02 7.448c-1.352 4.312.03 9.206 3.815 12.015L12.007 24l6.157-4.552c3.755-2.81 5.182-7.688 3.815-12.015l-6.16 4.58 2.343 7.45-6.157-4.597-6.158 4.58 2.358-7.433-6.188-4.55 7.63-.045L12.008 0l2.356 7.404 7.615.044z",
          "#EB5424",
        ],
      ],
      hosts: [],
      sites: [],
    },
    { name: "Keycloak", color: "#4D4D4D", word: null, paths: [], hosts: [], sites: [] },
  ]);

  const BY_KEY = new Map(PROVIDERS.map((p) => [p.name.toLowerCase(), p]));
  BY_KEY.set("twitter", BY_KEY.get("x"));
  BY_KEY.set("twitter / x", BY_KEY.get("x"));

  /** The known provider for a stored or detected name ("google" → Google), or null. */
  function provider(name) {
    if (typeof name !== "string") return null;
    return BY_KEY.get(name.trim().toLowerCase()) ?? null;
  }

  /** The provider's canonical name, or the trimmed free text (an unknown provider). */
  function canonicalName(name) {
    const known = provider(name);
    return known ? known.name : typeof name === "string" ? name.trim() : "";
  }

  /** Whether two provider names mean the same provider ("google" = "Google", "Twitter" = "X"). */
  function sameProvider(a, b) {
    const ca = canonicalName(a).toLowerCase();
    return !!ca && ca === canonicalName(b).toLowerCase();
  }

  /** Whether `hostname` is the provider's own site (no "save for google.com via Google"). */
  function isProviderSite(name, hostname) {
    const p = provider(name);
    if (!p || typeof hostname !== "string") return false;
    const host = hostname.toLowerCase().replace(/\.+$/, "");
    return p.sites.some((site) => host === site || host.endsWith(`.${site}`)) || p.hosts.some((re) => re.test(host));
  }

  // --- Detection -------------------------------------------------------------

  const DETECTED = PROVIDERS.filter((p) => p.word);

  /** "Sign in", "Log in", "Continue", "Anmelden", "Se connecter" … */
  const SIGN_IN =
    /\b(sign|log)\s*-?\s*(in|on|up)\b|\b(signin|login|logon|signup)\b|\bcontinue\b|\bweiter\b|\bfortfahren\b|\banmeld\w*|\beinlogg\w*|\bregistrier\w*|\bverbinden\b|\bse\s+connecter\b|\bconnexion\b|\bcontinuer\b|\binici(ar|e)\b|\bcontinuar\b|\bentrar\b|\bacceder\b|\bauthenticate\b/;
  /** Attribute hints of an icon-only provider button. */
  const AUTH_HINT = /social|oauth|sso|auth|login|log-in|signin|sign-in|sign_in|connect|provider|idp/;
  /** A site's own redirect endpoint: /auth/google, /users/auth/github, /login/oauth/apple, /connect/facebook … */
  const OWN_ENDPOINT = /(^|\/)(auth|oauth2?|login|log-in|signin|sign-in|sign_in|connect|social|sso|accounts?|omniauth|sociallogin|external-?login)(\/[\w.-]+)*\/(google(-oauth2)?|apple|microsoft|azure(ad)?|windowslive|live|facebook|github|twitter|x|discord|amazon|linkedin(-openid)?|okta)(\/|$|[?#._-])/;
  const QUERY_PROVIDER = /^(provider|connection|idp|strategy|kc_idp_hint|identity_provider|login_hint_provider)$/;
  const MAX_LABEL = 80;

  function wordProvider(text) {
    if (!text) return null;
    for (const p of DETECTED) if (p.word.test(text)) return p.name;
    return null;
  }

  function endpointName(word) {
    const w = word.toLowerCase().replace(/-oauth2$|-openid$/, "");
    if (w === "azure" || w === "azuread" || w === "windowslive" || w === "live") return "Microsoft";
    if (w === "twitter" || w === "x") return "X";
    return provider(w)?.name ?? null;
  }

  /**
   * The provider a link sends the user to: the provider's own sign-in page
   * (accounts.google.com, appleid.apple.com, github.com/login/oauth …) or the
   * site's redirect endpoint for it (/auth/google, ?connection=github).
   */
  function providerFromUrl(href, base) {
    if (typeof href !== "string" || !href.trim()) return null;
    let url;
    try {
      url = new URL(href, base);
    } catch {
      return null;
    }
    if (url.protocol !== "https:" && url.protocol !== "http:") return null;
    const host = url.hostname.toLowerCase();
    const path = url.pathname.toLowerCase();
    for (const p of DETECTED) {
      if (!p.hosts.some((re) => re.test(host))) continue;
      if (p.paths_oauth && !p.paths_oauth.test(path)) continue;
      return p.name;
    }
    const own = OWN_ENDPOINT.exec(path);
    if (own) return endpointName(own[4]);
    for (const [key, value] of url.searchParams) {
      if (QUERY_PROVIDER.test(key.toLowerCase())) {
        const name = endpointName(value.trim());
        if (name) return name;
      }
    }
    return null;
  }

  /** "Sign in with Google", "Mit Apple anmelden", "Continue with Microsoft" → the provider. */
  function providerFromLabel(label) {
    const text = normalize(label);
    if (!text || text.length > MAX_LABEL || !SIGN_IN.test(text)) return null;
    return wordProvider(text);
  }

  /**
   * An icon-only button ("G" logo, aria-less): its class / id / data
   * attributes / image name must name a provider *and* look like sign-in.
   */
  function providerFromHints(hints) {
    const text = normalize(hints);
    if (!text || !AUTH_HINT.test(text)) return null;
    // Class names glue words: "btn-google", "social_github", "googleLogin".
    const spaced = text.replace(/[-_./]+/g, " ").replace(/([a-z])(login|signin|auth|button|btn)\b/g, "$1 $2");
    return wordProvider(spaced);
  }

  function normalize(value) {
    return typeof value === "string" ? value.replace(/\s+/g, " ").trim().toLowerCase() : "";
  }

  const CLICKABLE = 'a[href], button, [role="button"], [role="link"], input[type="submit"], input[type="button"], input[type="image"]';

  function attr(el, name) {
    const v = el && typeof el.getAttribute === "function" ? el.getAttribute(name) : null;
    return typeof v === "string" ? v : "";
  }

  function hintsOf(el) {
    const parts = [attr(el, "class"), attr(el, "id"), attr(el, "name"), attr(el, "data-provider"), attr(el, "data-testid"), attr(el, "data-action"), attr(el, "title")];
    const img = typeof el.querySelector === "function" ? el.querySelector("img, title, [aria-label]") : null;
    if (img) parts.push(attr(img, "alt"), attr(img, "src"), attr(img, "aria-label"), img.textContent || "");
    return parts.join(" ");
  }

  /**
   * The provider of the "Sign in with …" control the user clicked (target =
   * the clicked node), or null. `pageUrl` resolves relative links.
   */
  function detectClick(target, pageUrl) {
    const el = target && typeof target.closest === "function" ? target.closest(CLICKABLE) : null;
    if (!el) return null;
    const tag = String(el.localName || el.tagName || "").toLowerCase();
    const label = attr(el, "aria-label") || (tag === "input" ? attr(el, "value") || attr(el, "alt") : el.textContent || "");
    if (normalize(label).length > MAX_LABEL * 2) return null; // a whole card, not a button
    const byLabel = providerFromLabel(label) || providerFromLabel(attr(el, "title"));
    if (byLabel) return byLabel;
    const href = tag === "a" ? attr(el, "href") : attr(el, "formaction") || attr(el, "data-href") || attr(el, "data-url");
    const byUrl = providerFromUrl(href, pageUrl);
    if (byUrl) return byUrl;
    // An icon-only or bare-name button ("Google") in a sign-in area.
    const bare = wordProvider(normalize(label));
    const byHints = providerFromHints(`${hintsOf(el)} ${bare ? "provider" : ""}`);
    if (byHints && (!bare || bare === byHints)) return byHints;
    if (bare && normalize(label).length <= 24 && signInContext(el)) return bare;
    return null;
  }

  /** A few ancestors up: a short block that says "sign in" ("Oder anmelden mit: [Google] [Apple]"). */
  function signInContext(el) {
    let node = el.parentElement;
    for (let depth = 0; node && depth < 4; depth++, node = node.parentElement) {
      const text = normalize(node.textContent || "");
      if (text.length > 400) return false;
      if (SIGN_IN.test(text) || AUTH_HINT.test(normalize(`${attr(node, "class")} ${attr(node, "id")}`))) return true;
    }
    return false;
  }

  // --- Logo ------------------------------------------------------------------

  const SVG_NS = "http://www.w3.org/2000/svg";

  /**
   * The provider's logo as an <svg> (size px), or a letter tile for an
   * unknown provider / one without a logo. `doc`: the document to build in.
   */
  function logo(name, size = 16, doc = globalThis.document) {
    const p = provider(name);
    const label = canonicalName(name);
    if (p && p.paths.length) {
      const svg = doc.createElementNS(SVG_NS, "svg");
      svg.setAttribute("viewBox", "0 0 24 24");
      svg.setAttribute("width", String(size));
      svg.setAttribute("height", String(size));
      svg.setAttribute("aria-hidden", "true");
      svg.setAttribute("class", "sso-logo");
      for (const [d, color] of p.paths) {
        const path = doc.createElementNS(SVG_NS, "path");
        path.setAttribute("d", d);
        path.setAttribute("fill", color ?? "currentColor");
        svg.append(path);
      }
      return svg;
    }
    const tile = doc.createElement("span");
    tile.className = "sso-logo sso-letter";
    tile.setAttribute("aria-hidden", "true");
    tile.textContent = (label[0] || "?").toUpperCase();
    tile.style.width = tile.style.height = `${size}px`;
    tile.style.fontSize = `${Math.round(size * 0.62)}px`;
    if (p?.color) tile.style.background = p.color;
    return tile;
  }

  globalThis.KeysteadSso = Object.freeze({
    PROVIDERS,
    NAMES: Object.freeze(PROVIDERS.map((p) => p.name)),
    provider,
    canonicalName,
    sameProvider,
    isProviderSite,
    providerFromUrl,
    providerFromLabel,
    providerFromHints,
    detectClick,
    logo,
  });
})();
