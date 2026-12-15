import { ssoProvider } from "../lib/sso";
import "../styles/sso.css";

/**
 * The logo of a single sign-on provider ("Google", "Apple" …): its brand
 * mark, or a letter tile for a provider the app has no logo for (free text,
 * Keycloak). Decorative – the provider's name is always written next to it.
 */
export function ProviderLogo({ provider, size = 16 }: { provider: string; size?: number }) {
  const known = ssoProvider(provider);
  if (known && known.paths.length) {
    return (
      <svg className="sso-logo" viewBox="0 0 24 24" width={size} height={size} aria-hidden focusable="false">
        {known.paths.map(([d, fill], i) => (
          <path key={i} d={d} fill={fill ?? "currentColor"} />
        ))}
      </svg>
    );
  }
  const letter = (known?.name ?? provider).trim().charAt(0).toUpperCase() || "?";
  return (
    <span
      className="sso-logo sso-letter"
      aria-hidden
      style={{ width: size, height: size, fontSize: Math.round(size * 0.62), background: known?.color }}
    >
      {letter}
    </span>
  );
}
