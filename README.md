<img src="assets/brand/rendered/ios-icon-light.png" width="76" height="76" alt="Homefellow’s folded crane">

# Homefellow

**It’s nice when someone else remembers.**

Sam adds oat milk to the grocery list from the shop. Jo checks the fridge
and crosses it off on the kitchen tablet. By the time Sam reaches the
dairy aisle, there’s one less thing to buy.

Homefellow brings a family’s calendars, lists, chores and home records
together. Each phone keeps its own copy, so you can make changes offline.
Devices catch up when they can reach the mailbox and sync. Household changes are encrypted
end to end. You don’t need a Homefellow account or a computer running at home.

![The Riveras around the breakfast table](apps/web/ui/riveras/breakfast.webp)

## Try it with the Riveras

[Build and start the browser preview](apps/web/README.md#run-it) with Node 24,
Rust and a WASI toolchain. Run `python3 scripts/local.py doctor` to see
what’s missing. After setup, `python3 scripts/local.py up` prints a local
link to Sam’s day. Stop with Ctrl+C or `python3 scripts/local.py down`.
Use a wide desktop window for two views at once.

1. Choose **iPhone** in the layout menu. If you started at Welcome,
   select **Explore the Riveras**, then **Skip intro** to open Sam’s day.
2. Select **Side by side** (the two panes beside Sam). Choose **Kitchen**
   for the second device and open **Lists** there.
3. Select **Pause sync**. Scroll down Sam’s Today page to **Groceries**.
   Type **Oat milk** in **Add to Groceries** and press Enter.
   Only Sam sees it.
4. Select **Resume sync**. When Oat milk appears in Kitchen, check it off
   there. Watch it leave Sam’s list.

The Riveras are fictional. The preview runs the shared Rust core with a
simulated mailbox and separate device databases in one browser profile.
**Use made-up data only.** On a small screen, switch devices in Preview
controls. See [browser coverage and limits](apps/web/COVERAGE.md).

### Try Ask

On Sam’s phone, open **Ask**. Suggested questions replay recorded examples
and run the tools against the current demo. Suggestions can change as you
edit the household. To ask your own questions, give the preview server a
[compatible model file](apps/web/README.md#local-ask) and load it in the
browser. Ask can guess a time, so check the date and time before confirming
an event. Calendar additions always need confirmation.
Other eligible additions can be automatic if you enable that setting.

## Where to start

Homefellow is in development. The [Apple](apps/apple/README.md) and
[Android](apps/android/README.md) apps have native interfaces. An iPad or
Android tablet can become a **Family Screen** with a limited view of the
household. The Mac has its own desktop app. On 32-bit Android,
Ask needs a model host. The browser preview lets you explore the flows
without installing a native app.

- **Explore the design** in the [product guide and roadmap](docs/product.md),
  [architecture](docs/architecture.md) and [client guide](docs/clients.md).
- **Run one test** from a [fresh clone](CONTRIBUTING.md#first-check-from-a-fresh-clone),
  then [change an appliance reminder](CONTRIBUTING.md#change-an-appliance-reminder).
- **Follow a change** through [sync and recovery](docs/sync.md), the
  [mailbox](crates/mailbox/README.md) and the optional [home node](docs/home-node.md).
- **Host a home** with [independent native builds](docs/independent-builds.md)
  and an optional [static invitation page](services/links/README.md).
- **Explore model development** with the [local training example](docs/model-development.md)
  and [public benchmark](bench/README.md).

Use the browser preview or a Dev build with disposable local services for
local work. Standard builds can use project-hosted downloads and relays.
Nightly targets project staging. Hosting an invitation page alone leaves
creation and recovery defaults unchanged. For independent distribution,
[configure your own services and app identities](docs/independent-builds.md).

## Contribute

A small reproduction, a documentation correction or a failing test is a
good first contribution. See [how to contribute](CONTRIBUTING.md) and the
[code of conduct](CODE_OF_CONDUCT.md). Use fictional examples in reports
and screenshots. Keep personal calendars, photos and household exports
on your device. [Report security concerns privately](SECURITY.md#reporting-a-vulnerability).

## License and credits

All original Homefellow material, including the code, docs, examples and artwork,
is available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your
choice. Homefellow reserves its [branding rights](CREDITS.md#artwork).
Forks are welcome. Please make clear who publishes your version and never
imply Homefellow endorses it. [Third-party materials](docs/distribution.md)
keep their own terms.
