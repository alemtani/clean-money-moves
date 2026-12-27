// A stub of Google's sign-in for the E2E run. Its page asks for an account name and sends the
// browser back with a code; its token endpoint swaps a code, once, for that account's ID token,
// checking the PKCE secret as Google does.
import { createHash, randomUUID } from "node:crypto";
import { createServer } from "node:http";

const port = Number(process.env.GOOGLE_STUB_PORT ?? 8789);
/** Each unused code's account name, challenge and redirect address. */
const codes = new Map();

const base64url = (json) => Buffer.from(JSON.stringify(json)).toString("base64url");

function idToken(name, clientId) {
  const now = Math.floor(Date.now() / 1000);
  const claims = {
    iss: "https://accounts.google.com",
    aud: clientId,
    sub: `google-${name}`,
    email: `${name}@example.com`,
    email_verified: true,
    iat: now,
    exp: now + 3600,
  };
  return `${base64url({ alg: "RS256", kid: "1" })}.${base64url(claims)}.c2lnbmF0dXJl`;
}

function page(url) {
  const hidden = [...url.searchParams]
    .map(([name, value]) => `<input type="hidden" name="${name}" value="${value}">`)
    .join("");
  return `<!doctype html><title>Stub Google</title><form action="/choose">${hidden}
    <label>Account <input name="account"></label><button>Continue</button>
    <button name="cancel" value="1">Cancel</button></form>`;
}

function choose(url) {
  const query = url.searchParams;
  const back = new URL(query.get("redirect_uri"));
  back.searchParams.set("state", query.get("state"));
  if (query.has("cancel")) {
    back.searchParams.set("error", "access_denied");
  } else {
    const code = randomUUID();
    codes.set(code, {
      name: query.get("account"),
      challenge: query.get("code_challenge"),
      redirect: query.get("redirect_uri"),
    });
    back.searchParams.set("code", code);
  }
  return back.toString();
}

createServer((req, res) => {
  const url = new URL(req.url, `http://127.0.0.1:${port}`);
  const json = (status, body) =>
    res.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));
  if (url.pathname === "/auth") {
    res.writeHead(200, { "content-type": "text/html" }).end(page(url));
  } else if (url.pathname === "/choose") {
    res.writeHead(302, { location: choose(url) }).end();
  } else if (url.pathname === "/token") {
    let body = "";
    req.on("data", (chunk) => (body += chunk));
    req.on("end", () => {
      const form = new URLSearchParams(body);
      const issued = codes.get(form.get("code"));
      codes.delete(form.get("code"));
      const secret = createHash("sha256").update(form.get("code_verifier") ?? "");
      const good =
        issued?.challenge === secret.digest("base64url") &&
        issued.redirect === form.get("redirect_uri");
      if (!good) return json(400, { error: "invalid_grant" });
      const id_token = idToken(issued.name, form.get("client_id"));
      json(200, { access_token: "unused", token_type: "Bearer", expires_in: 3599, id_token });
    });
  } else {
    res.writeHead(200).end("google stub");
  }
}).listen(port, "127.0.0.1");
