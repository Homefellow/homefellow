// Render a handoff only. The app and mailbox decide whether an invitation can be used.
export function decodeInvite(text) {
  if (typeof text !== "string" || text.length > 8192) return null;
  const raw = text.trim().toLowerCase();
  const parts = /^hf1-([0-9a-f]{32})-([a-z2-7]{32})-((?:[0-9a-f]{2}){1,256})$/.exec(raw);
  if (!parts) return null;
  const [, household, code, address] = parts;
  const bytes = Uint8Array.from(address.match(/../g), (pair) => parseInt(pair, 16));
  let mailbox;
  try {
    mailbox = new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return null;
  }
  if (!mailbox || /[\s\u0000-\u001f]/.test(mailbox)) return null;
  return { raw, household, code, mailbox };
}

export function extractInvite(hash, search) {
  if (hash.length + search.length > 8192) return null;
  const fragment = hash.replace(/^#/, "");
  const values = new URLSearchParams(search).getAll("invite");
  if (fragment) return values.length ? null : decodeInvite(fragment);
  return values.length === 1 ? decodeInvite(values[0]) : null;
}

export function appLink(invite) {
  return "__SCHEME__://join?invite=" + invite.raw;
}

export function webLink(invite) {
  return "https://__HOST__/join/#" + invite.raw;
}
