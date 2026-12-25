import { appLink, extractInvite } from "./invite.mjs";

const open = document.getElementById("open");
const copy = document.getElementById("copy");
const status = document.getElementById("status");
function render() {
  const invite = extractInvite(location.hash, location.search);
  open.removeAttribute("href");
  status.textContent = "";
  document.getElementById("ready").hidden = !invite;
  document.getElementById("missing").hidden = Boolean(invite);
  if (invite) open.href = appLink(invite);
}

copy.addEventListener("click", async () => {
  const invite = extractInvite(location.hash, location.search);
  if (!invite) return;
  try {
    await navigator.clipboard.writeText(invite.raw);
    status.textContent = "Copied. Choose Join in the app and paste the code.";
  } catch {
    status.textContent = "Copy the original invitation from your message and paste it in the app.";
  }
});
addEventListener("hashchange", render);
addEventListener("pageshow", render);
render();
