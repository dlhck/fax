const $ = (selector) => document.querySelector(selector);
const still = matchMedia("(prefers-reduced-motion: reduce)");

// The line that a fax machine prints at the top of each page.
const now = new Date();
const stamp = now.toLocaleDateString("en-GB", { day: "numeric", month: "short", year: "numeric" })
  + " " + now.toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit" });
for (const date of document.querySelectorAll(".date")) date.textContent = stamp;

// The display of the machine: the page that goes into the slot.
const pages = [...document.querySelectorAll("[data-page]")];
function showProgress() {
  const end = document.documentElement.scrollHeight - innerHeight;
  const part = end > 0 ? Math.min(scrollY / end, 1) : 1;
  const current = pages.findLast((page) => page.getBoundingClientRect().top < innerHeight / 2) ?? pages[0];
  const text = scrollY < 40 ? "Ready to send"
    : part > 0.995 ? `Sent, ${pages.length} pages OK`
    : `Sending page ${current.dataset.page} of ${pages.length}`;
  if ($("#display-text").textContent !== text) $("#display-text").textContent = text;
  $("#meter").style.clipPath = `inset(0 ${100 - part * 100}% 0 0)`;
}
addEventListener("scroll", showProgress, { passive: true });
addEventListener("resize", showProgress);
showProgress();

// The tones of a phone keypad. Off until the visitor turns them on.
const TONES = { j: [697, 1209], k: [697, 1336], x: [770, 1209], s: [770, 1336], e: [852, 1209], z: [852, 1336] };
let audio = null;
function beep(tones) {
  if (audio?.state !== "running") return;
  const gain = audio.createGain();
  const end = audio.currentTime + 0.1;
  gain.gain.setValueAtTime(0.06, audio.currentTime);
  gain.gain.setTargetAtTime(0, end - 0.02, 0.006);
  gain.connect(audio.destination);
  for (const tone of tones) {
    const oscillator = new OscillatorNode(audio, { frequency: tone });
    oscillator.connect(gain);
    oscillator.start();
    oscillator.stop(end + 0.03);
  }
}
$("#sound").addEventListener("click", async ({ currentTarget: button }) => {
  const on = button.getAttribute("aria-pressed") !== "true";
  button.setAttribute("aria-pressed", on);
  button.textContent = on ? "Sound on" : "Sound off";
  audio ??= new AudioContext();
  await (on ? audio.resume() : audio.suspend());
  beep(TONES.j);
});

// The scan: the 1-bit image gives way to the real one.
function scan() {
  if (still.matches) return;
  const options = { duration: 2600, easing: "steps(65)", delay: 500, fill: "backwards" };
  $(".dither").animate({ clipPath: ["inset(0)", "inset(100% 0 0)"] }, options);
  $(".beam").animate({ transform: ["none", "translateY(100%)"], opacity: [1, 1] }, options);
}
$("#rescan").hidden = still.matches;
$("#rescan").addEventListener("click", scan);
const scanner = new IntersectionObserver((entries) => {
  if (!entries.some((entry) => entry.isIntersecting)) return;
  scanner.disconnect();
  scan();
}, { threshold: 0.35 });
// The scanner passes through the window while the paper comes out, so wait for the end of that.
Promise.allSettled($("#paper").getAnimations().map((animation) => animation.finished))
  .then(() => scanner.observe($("#scanner")));

// The demo inbox.
const inbox = $("#inbox");
const status = $("#inbox-status");
const mails = [
  ["Theo Brandt", "Q4 roadmap: need your sign-off"],
  ["Maya Okafor", "Re: Contract review before Friday"],
  ["Build bot", "Deploy to staging succeeded"],
  ["Cobalt Coffee", "Your receipt from Cobalt Coffee"],
  ["The Weekly Byte", "Issue 142: Rust on the desktop"],
  ["Northwind Outfitters", "Winter sale: 30% off jackets"],
  ["Skyline Air", "Check-in is open for your flight"],
].map(([from, subject], index) => {
  const row = document.createElement("div");
  row.className = "row";
  row.id = `mail-${index}`;
  row.setAttribute("role", "option");
  row.innerHTML = "<b></b><span class=subject></span><span class=star></span>";
  row.children[0].textContent = from;
  row.children[1].textContent = subject;
  row.addEventListener("click", () => { current = index; draw("Press e to archive it."); });
  return { from, row, starred: false, selected: false, archived: false };
});
const zero = document.createElement("p");
zero.className = "zero";
zero.innerHTML = "Inbox zero.<br>Press z to get it back.";
inbox.append(...mails.map((mail) => mail.row), zero);

let current = 0;
const past = [];
const open = () => mails.filter((mail) => !mail.archived);

function draw(message) {
  mails.forEach((mail, index) => {
    mail.row.hidden = mail.archived;
    mail.row.classList.toggle("now", index === current && !mail.archived);
    mail.row.setAttribute("aria-selected", mail.selected);
    mail.row.children[2].textContent = mail.starred ? "★" : "";
    mail.row.setAttribute("aria-label", `${mail.from}, ${mail.row.children[1].textContent}${mail.starred ? ", starred" : ""}`);
  });
  zero.hidden = open().length > 0;
  if (open().length) inbox.setAttribute("aria-activedescendant", `mail-${current}`);
  else inbox.removeAttribute("aria-activedescendant");
  if (message) status.textContent = message;
}
function remember() {
  past.push({ current, mails: mails.map(({ starred, selected, archived }) => ({ starred, selected, archived })) });
}
function move(step) {
  const list = open();
  const next = list[list.indexOf(mails[current]) + step];
  if (next) current = mails.indexOf(next);
  draw(next ? next.from : "That is the end of the list.");
}
const actions = {
  j: () => move(1),
  k: () => move(-1),
  x() {
    remember();
    mails[current].selected = !mails[current].selected;
    const count = mails.filter((mail) => mail.selected).length;
    draw(count ? `${count} selected. e archives ${count === 1 ? "it" : "them all"}.` : "Nothing selected.");
  },
  s() {
    remember();
    mails[current].starred = !mails[current].starred;
    draw(mails[current].starred ? "Starred." : "Star removed.");
  },
  e() {
    remember();
    const selected = mails.filter((mail) => mail.selected);
    const gone = selected.length ? selected : [mails[current]];
    for (const mail of gone) Object.assign(mail, { archived: true, selected: false });
    if (mails[current].archived && open().length) {
      current = mails.indexOf(mails.slice(current).find((mail) => !mail.archived) ?? open().at(-1));
    }
    draw(`${gone.length} archived. z brings ${gone.length === 1 ? "it" : "them"} back.`);
  },
  z() {
    const last = past.pop();
    if (!last) return draw("Nothing to undo.");
    current = last.current;
    last.mails.forEach((state, index) => Object.assign(mails[index], state));
    draw("Undone.");
  },
};
const releases = {};
function press(key) {
  beep(TONES[key]);
  const button = $(`[data-key=${key}]`);
  button.classList.add("down");
  clearTimeout(releases[key]);
  releases[key] = setTimeout(() => button.classList.remove("down"), 110);
  if (open().length || key === "z") actions[key]();
}
$(".desk").addEventListener("keydown", (event) => {
  if (event.metaKey || event.ctrlKey || event.altKey) return;
  const key = { ArrowDown: "j", ArrowUp: "k" }[event.key] ?? event.key;
  if (!Object.hasOwn(actions, key)) return;
  event.preventDefault();
  // Only the move keys repeat. Otherwise a long press on e empties the inbox.
  if (event.repeat && key !== "j" && key !== "k") return;
  press(key);
});
for (const button of document.querySelectorAll("[data-key]")) {
  button.addEventListener("click", (event) => {
    press(button.dataset.key);
    // Safari does not focus a button on a click, so the keyboard would not reach the demo.
    if (event.detail) inbox.focus({ preventScroll: true });
  });
}
draw(matchMedia("(hover: none)").matches ? "Tap the keys." : "Click the list, then press j.");

// The smart filters. The scores are invented and are in the page.
const FILTERS = {
  trips: "This one is on. Fax adds your label Travel to them in Gmail.",
  money: "This one is in Preview. Gmail stays as it is.",
  builds: "This one is on. It can skip the inbox and be marked as read.",
};
function sort() {
  const filter = $("[name=filter]:checked").value;
  const rows = [...document.querySelectorAll("#matches li")];
  for (const row of rows) {
    row.dataset.score = `${row.dataset[filter]}%`;
    row.classList.toggle("match", row.dataset[filter] >= 70);
  }
  const count = rows.filter((row) => row.classList.contains("match")).length;
  $("#sorted-status").textContent = `${count} of ${rows.length} match. ${FILTERS[filter]}`;
}
$(".orders").addEventListener("change", sort);
sort();
