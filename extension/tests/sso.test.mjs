// Run: node --test extension/tests/*.test.mjs
// "Sign in with Google / Apple / …" (lib/sso.js): provider names, detection
// of a click on a page's provider button (labels, links, icon-only buttons)
// on the small fake DOM, and no false alarms on ordinary buttons.

import { test } from "node:test";
import assert from "node:assert/strict";
import fs from "node:fs";
import vm from "node:vm";
import { createDocument, installGlobals } from "./helpers/mini-dom.mjs";

installGlobals();
vm.runInThisContext(fs.readFileSync(new URL("../chrome/lib/sso.js", import.meta.url), "utf8"), { filename: "sso.js" });
const Sso = globalThis.KeysteadSso;

const PAGE = "https://shop.example.com/login";
/** Clicks the element with id="t" in `html`: the provider the detector reports. */
function clicked(html) {
  const { document } = createDocument(html);
  const target = document.querySelector("#t");
  assert.ok(target, "test markup needs id=t");
  return Sso.detectClick(target, PAGE);
}

test("provider names: case, aliases, unknown names", () => {
  assert.equal(Sso.provider("google")?.name, "Google");
  assert.equal(Sso.provider(" Twitter ")?.name, "X");
  assert.equal(Sso.provider("Firmen-SSO"), null);
  assert.equal(Sso.canonicalName("github"), "GitHub");
  assert.equal(Sso.canonicalName(" Firmen-SSO "), "Firmen-SSO");
  assert.ok(Sso.sameProvider("twitter", "X"));
  assert.ok(!Sso.sameProvider("", ""));
  assert.ok(!Sso.sameProvider("Google", "Apple"));
});

test("the provider's own site is not a site that signs in with it", () => {
  assert.ok(Sso.isProviderSite("Google", "accounts.google.com"));
  assert.ok(Sso.isProviderSite("Google", "mail.google.com"));
  assert.ok(Sso.isProviderSite("Microsoft", "login.microsoftonline.com"));
  assert.ok(!Sso.isProviderSite("Google", "notgoogle.com"));
  assert.ok(!Sso.isProviderSite("Google", "shop.example.com"));
});

test("labels in several languages", () => {
  assert.equal(Sso.providerFromLabel("Sign in with Google"), "Google");
  assert.equal(Sso.providerFromLabel("Continue with Apple"), "Apple");
  assert.equal(Sso.providerFromLabel("Mit Microsoft anmelden"), "Microsoft");
  assert.equal(Sso.providerFromLabel("Weiter mit Facebook"), "Facebook");
  assert.equal(Sso.providerFromLabel("Se connecter avec GitHub"), "GitHub");
  assert.equal(Sso.providerFromLabel("Log in with X"), "X");
  assert.equal(Sso.providerFromLabel("Login with Twitter"), "X");
  assert.equal(Sso.providerFromLabel("Sign up with LinkedIn"), "LinkedIn");
  assert.equal(Sso.providerFromLabel("Login with Amazon"), "Amazon");
  // Provider named, but no sign-in wording – or sign-in wording without provider.
  assert.equal(Sso.providerFromLabel("Download on the Apple App Store"), null);
  assert.equal(Sso.providerFromLabel("Sign in"), null);
  assert.equal(Sso.providerFromLabel("Continue with email"), null);
  assert.equal(Sso.providerFromLabel("Box"), null);
});

test("links: the provider's sign-in page or the site's own redirect endpoint", () => {
  const at = (href) => Sso.providerFromUrl(href, PAGE);
  assert.equal(at("https://accounts.google.com/o/oauth2/v2/auth?client_id=x"), "Google");
  assert.equal(at("https://appleid.apple.com/auth/authorize?x=1"), "Apple");
  assert.equal(at("https://login.microsoftonline.com/common/oauth2/v2.0/authorize"), "Microsoft");
  assert.equal(at("https://github.com/login/oauth/authorize?client_id=x"), "GitHub");
  assert.equal(at("https://www.facebook.com/v19.0/dialog/oauth?x"), "Facebook");
  assert.equal(at("https://discord.com/oauth2/authorize?x"), "Discord");
  assert.equal(at("/auth/google"), "Google");
  assert.equal(at("/users/auth/github?origin=x"), "GitHub");
  assert.equal(at("/login/oauth/apple"), "Apple");
  assert.equal(at("https://tenant.auth0.com/authorize?connection=google-oauth2"), "Google");
  assert.equal(at("/connect/azuread"), "Microsoft");
  // Plain pages of the providers, and look-alike paths, are not sign-ins.
  assert.equal(at("https://github.com/example/repo"), null);
  assert.equal(at("https://www.facebook.com/examplepage"), null);
  assert.equal(at("/blog/google-ads-tips"), null);
  assert.equal(at("/products/apple-pie"), null);
  assert.equal(at("javascript:void(0)"), null);
});

test("a button with a 'Sign in with' label, also when the click hits its icon", () => {
  assert.equal(clicked(`<button id="t" type="button">Sign in with Google</button>`), "Google");
  assert.equal(
    clicked(`<button type="button"><img id="t" src="g.svg" alt=""><span>Mit Apple anmelden</span></button>`),
    "Apple",
  );
  assert.equal(clicked(`<div role="button" aria-label="Continue with Microsoft"><span id="t"></span></div>`), "Microsoft");
});

test("a link to the provider or to the site's endpoint", () => {
  assert.equal(clicked(`<a id="t" href="/auth/github">GitHub</a>`), "GitHub");
  assert.equal(clicked(`<a id="t" href="https://accounts.google.com/o/oauth2/auth?x=1"><span>G</span></a>`), "Google");
});

test("icon-only buttons by their class / data attributes", () => {
  assert.equal(clicked(`<button id="t" type="button" class="btn social-login btn-google"></button>`), "Google");
  assert.equal(clicked(`<button id="t" type="button" data-provider="discord" class="oauth"></button>`), "Discord");
});

test("icon-only provider tiles like Epic Games' login page", () => {
  assert.equal(clicked(`<div><button type="button" class="social" data-testid="login-with-google"><img id="t" src="g.svg" alt=""></button></div>`), "Google");
  assert.equal(clicked(`<a id="t" href="https://www.epicgames.com/id/login/apple?prompt=x"><span></span></a>`), "Apple");
  assert.equal(clicked(`<button id="t" type="button" aria-label="Mit Facebook anmelden"></button>`), "Facebook");
});

test("a bare provider name inside a sign-in block", () => {
  assert.equal(
    clicked(`<div><p>Or sign in with</p><div><button id="t" type="button">Google</button><button type="button">Apple</button></div></div>`),
    "Google",
  );
});

test("ordinary buttons and links are not sign-ins", () => {
  assert.equal(clicked(`<button id="t" type="submit">Sign in</button>`), null);
  assert.equal(clicked(`<a id="t" href="https://www.apple.com/shop">Apple Store</a>`), null);
  assert.equal(clicked(`<div><p>Our partners</p><button id="t" type="button">Google</button></div>`), null);
  assert.equal(clicked(`<button id="t" type="button" class="close">x</button>`), null);
  assert.equal(clicked(`<p id="t">Sign in with Google</p>`), null); // not clickable
});
