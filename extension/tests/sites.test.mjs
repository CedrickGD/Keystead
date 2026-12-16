import { test } from "node:test";
import assert from "node:assert/strict";
import { loginWebsite } from "../chrome/lib/sites.js";

test("login websites preserve explicit intranet URLs and accept bare web addresses", () => {
  assert.equal(loginWebsite("  "), "");
  assert.equal(loginWebsite("http://nas:8080/login"), "http://nas:8080/login");
  assert.equal(loginWebsite("https://router"), "https://router/");
  assert.equal(loginWebsite("example.com:8443/path"), "https://example.com:8443/path");
  assert.equal(loginWebsite("localhost:8080"), "https://localhost:8080/");
  assert.equal(loginWebsite("[::1]:8080"), "https://[::1]:8080/");
});

test("login websites reject ambiguous words, non-web schemes and embedded credentials", () => {
  for (const raw of ["word", "javascript:1234", "ftp://example.com", "https://user@example.com", "https://["]) {
    assert.equal(loginWebsite(raw), null, raw);
  }
});
