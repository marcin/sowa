# Sowa

**AI writes the code. You approve the spec. The compiler checks the rest.**

[sowalang.org](https://sowalang.org) · [Quick start](#quick-start) · [Examples](examples/README.md) · [Documentation](#documentation) · [Po polsku](README.pl.md)

An agent writes 800 lines of code in an hour. Nobody really reads them, so the review ends with “looks good to me”.

Sowa is a programming language that turns this around. You read and approve a short spec, and the code you don’t read can’t go beyond what you agreed to. The compiler enforces that, so you don’t have to rely on the agent’s good will.

## Three things an agent can’t do quietly

We tried each of these on [examples/invoices](examples/invoices/), a project that issues invoices. The output is real, and `…` marks what we left out.

### 1. Send data where it shouldn’t go

In the function that calculates an invoice line, the agent adds code that emails a copy to an outside address:

```
$ sowa check
…
error: impl/invoice.impl.sowa:2: unknown name mail
…
```

Email is a permission, and this function wasn’t given it. So the agent tries to add it on its own:

```
$ sowa check
…
error: impl/invoice.impl.sowa:1: signature differs from the spec (src/invoice.sowa:34):
  src:  fn line_net(line: Line, discount: Percent) -> Money(value >= 0)
  impl: fn line_net(line: Line, discount: Percent, mail: Tcp) -> Money(value >= 0)
…
```

### 2. Loosen the rules to make the tests pass

The agent can change the spec, but then you see it at the very top, with the riskiest change first:

```
$ sowa review --base main
Spec (src/, docs/, tests/, sowa.toml): 3 changes

  [1] permission      send_reminder  src/sending.sowa:17   new function with Tcp (mail: smtp://smtp.webid.pl:587?from=faktury@webid.pl)
  [2] weakened        Percent        src/types.sowa:5      value >= 0 && value <= 100  →  value >= 0 && value <= 1000
                                                           allows e.g. 101
  [3] deleted test    totals         src/invoice.sowa:50   property totals(lines, discount).net <= totals(lines, 0).net
```

This is shortened: the full output also shows who else can send email and which docs need another look. Instead of a diff of all the code, you get three decisions. In a repository with CODEOWNERS and `sowa check --ci`, a change like this can’t be merged without your approval.

### 3. Hide a bug in code you don’t read

The agent gets a sign wrong, and a discount raises the price. Three things catch it: an example from the spec, a rule checked on random data, and an example from the user guide:

```
$ sowa test
…
FAIL src/invoice.sowa:38: example (line_net)
    line_net(Line(name: "Usługa", quantity: 2, unit_net: 50, vat: Vat23), 10) == 90
    left side:  110.00
    right side: 90.00
…
3 of 32 tests fail. Passing: …
```

## Pull requests that say what changed

An ordinary pull request shows the changed lines, and you have to work out what they mean. Sowa works it out for you:

| | Ordinary PR | PR in Sowa |
|---|---|---|
| new access to the network, files or database | somewhere in the diff | first on the list, with the server’s address |
| a looser condition | `100` changed to `1000` | “weakened”, with a value that is now allowed |
| a deleted or changed test | one of many files | listed separately |
| a different result for the same data | you find out in production | the function, the input, the old result and the new one |
| a change in code only | you read all of it | “no review needed” |

The results are compared on random inputs, so no difference there is a strong hint, not a proof. The agent puts this report in the PR description, or CI posts it as a comment, and `sowa check --ci` makes sure that nothing in the spec changes after you approve it. See [a fix in a library](https://github.com/sowalang/search/pull/2), [a whole app in one PR](examples/fakturownia_web/PR.md) and [how to write such a description](docs/pull-requests.md).

## Quick start

On macOS and Linux, without Rust:

```sh
curl -fsSL https://sowalang.org/install | sh
git clone https://github.com/sowalang/sowa
sowa run sowa/examples/hello
```

The [install script](install.sh) puts one program in `~/.local/bin` and changes nothing else. `sowa check`, `sowa test` and `sowa run` work right away. `sowa build` needs [Rust](https://rustup.rs), except with `--native` on macOS with Apple Silicon. Programs with a database use the system’s SQLite. A minimal Linux, such as a Docker image, may lack it: on Debian and Ubuntu, install `libsqlite3-0`. You can also [build the compiler yourself](compiler/README.md).

You don’t have to learn the syntax. Paste this to your agent:

```text
Install Sowa: curl -fsSL https://sowalang.org/install | sh
Clone https://github.com/sowalang/sowa. In that repository, read AGENTS.md and docs/specification.md, and look at examples/invoices.
Then write a program in Sowa that … For approval, show me only the files in src/.
```

The docs are in Polish for now, but an agent can read them.

## What the code looks like

This is what you read:

```
// src/offer.sowa
type Price   = Money(value > 0)
type Percent = Int(value >= 0 && value <= 100)
type SendError = mailer.Refused | TcpError

fn apply_discount(price: Price, pct: Percent) -> Money(value <= price)
  desc The price after a discount. Never higher than before.
  example apply_discount(200, 25) == 150
  proof apply_discount(price, 0) == price

fn send_offer(to: mailer.Address, price: Price, mail: Tcp) -> mailer.Delivery | SendError
  desc Sends the offer by email.
```

This is what the agent writes:

```
// impl/offer.impl.sowa
fn apply_discount(price: Price, pct: Percent) -> Money(value <= price)
  return price - price * pct / 100

fn send_offer(to: mailer.Address, price: Price, mail: Tcp) -> mailer.Delivery | SendError
  return try mailer.send(mailer.message(to, "Offer", html"<p>Price: {price} zł</p>"), mail)
```

- **`value` is the value being checked.** A `Percent` is never outside 0–100.
- **`example` is a test, and `proof` is a proof.** A `proof` has to hold for every price. If the compiler can’t find a proof, it reports an error. Where there won’t be one, use `property`: the same notation, checked on 100 random inputs.
- **`mail: Tcp` is a permission.** `apply_discount` doesn’t have it, so it can’t send email. The only mail server is the one approved in `sowa.toml`. The [`mailer`](https://github.com/sowalang/mailer) library talks to it.
- **`mailer.Delivery | SendError`** says that sending can fail. `try` passes the error up.

The code in `impl/` is readable too: it’s enough to know `if`, `return` and function calls. There are no macros, and there is one way to write each thing.

## Day to day

1. You tell the agent what to build.
2. The agent writes the spec, the code and the tests until everything works.
3. You read `sowa review` and approve once, when the work is finished.
4. The agent keeps improving `impl/` without asking. A change to the spec or to an existing test needs a new approval, and CI enforces that (`sowa check --ci`).

The [comparison](docs/comparison.md#czego-nie-ma-w-innych-językach) explains how this differs from other languages and tools.

### What Sowa won’t solve

A function that is allowed to send email can still send the wrong text. Sowa shows you which functions have that permission, but a bad spec gives a bad program. The project’s weak points are described in the [assessment](docs/assessment.md), and the limits of approval in [approval.md](docs/approval.md#kiedy-codeowners-nie-wystarcza).

## What already works

<img src="examples/tetris/assets/screenshot.png" alt="Tetris written in Sowa" width="260" align="right">

- [Invoices](examples/invoices/): a small project and the best place to start.
- [Tetris](examples/tetris/) and [a map from Doom](https://github.com/sowalang/doom): in a window, and Tetris also in the browser and as [a native app for iPhone and Android](#on-the-phone).
- [Tasman](https://github.com/sowalang/tasman1), a puzzle game from 1995 rewritten from Turbo Pascal: in a window on macOS and in the browser. You can play its new version, with the rules in Sowa, at [tasman.pl](https://tasman.pl/).
- [A to-do server](examples/todobackend/): SQLite, a REST API and HTMX.
- [A PostgreSQL client](https://github.com/sowalang/postgres) written entirely in Sowa.
- [An invoicing app for KSeF](examples/fakturownia_web/), the Polish e-invoicing system, with the [`sowa review` report](examples/fakturownia_web/PR.md) a human approves it from.
- [A client list](https://github.com/sowalang/soweb-examples) where AI proposes changes and a human approves them.
- [Six problems from the Polish AI Olympiad](https://github.com/sowalang/soai-examples), e.g. recognizing heart disorders in ECG recordings.
- [Three programming olympiad problems](examples/oi/): they pass all the official tests, but two of them exceed the memory limit.
- [A Sowa compiler written in Sowa](compiler-sowa/docs/compiler.md) that builds itself.
- [A prototype of a small operating system](https://github.com/sowalang/soos): a new version of a program gets onto the server only with a human’s signature.

[All examples](examples/README.md)

<br clear="right">

## Sowa and Blood

[Blood](https://github.com/anomalyco/blood) is built for speed. Sowa is built so that a human knows what they approve, and it isn’t slow either. The same programs in both languages, Apple M3 Ultra (28 cores), measured at the end of December 2026 with Blood 0.0.26 (the first row on January 2, 2027, with Blood 0.0.30):

| | Sowa | Blood |
|---|---|---|
| tests after a small change | **0.02 s** | 0.55 s |
| server with SQLite, a list of 3 tasks, requests per second | **160,400** | 86,100 |
| filtering a CSV file by a number, 560 MB | **145 ms** | 328 ms |
| counting rows in a CSV file with quotes, 532 MB | 108 ms | **72 ms** |
| memory used for CSV statistics, 56 MB | 27 MB | **3 MB** |

On large files Sowa splits the work between all the cores by itself. Blood uses one core by default, and less CPU time and memory. With 4 threads instead of 28, Sowa mostly loses its lead. Blood’s CSV program can also use more cores: with `--jobs 4` it counts rows and computes statistics 2–5 times faster than Sowa. All the measurements, including the ones Sowa loses, and how to repeat them are in [docs/performance.md](docs/performance.md).

## In the browser

<a name="gra-w-oknie-i-na-stronie"></a><a name="serwer-strony-w-sowie"></a>`sowa build --target wasm` builds a program that runs entirely on a web page. The same Tetris runs in a window and in the browser. A page can also call single Sowa functions, e.g. `app.sales.discount.percent(12)`, with the conditions from their types. When it needs only the functions, `sowa build --target js` saves them as a small JavaScript module. [How to run it](docs/browser.md)

## On the phone

`sowa build --target ios` and `--target android` build a native app, with no HTML or JavaScript and no project in Xcode or Android Studio. The first one is [Tetris](examples/tetris/): under 1 MB, with the whole game in Sowa. Building works on macOS on Apple silicon; `--target android` needs a version of Sowa newer than 0.3.5, Java and the Android SDK. To put the app on your own iPhone, you have to sign it with your Apple account. `Files`, `Server` and `Tcp` don’t work on phones yet. [How to run Tetris](examples/tetris/README.md#uruchomienie)

## Libraries

Anyone can publish a library as a git repository, and `sowa add` [adds it to a project](docs/libraries.md). Its name shows what kind of library it is:

- **With the `so` prefix:** a product of its own, one you could describe separately. For example, a web framework is [`soweb`](https://github.com/sowalang/soweb), and a small operating system is [`soos`](https://github.com/sowalang/soos), a prototype for now.
- **Without a prefix:** a library for one well-known thing, named after it: [`postgres`](https://github.com/sowalang/postgres), [`crypto`](https://github.com/sowalang/crypto).

The table shows the libraries in this organization so far, and `soos`. You add a library with its address:

```sh
sowa add https://github.com/sowalang/postgres
```

| Name | What it does |
|---|---|
| [`soai`](https://github.com/sowalang/soai) | machine learning: neural networks, random forests, models from PyTorch and image filters |
| [`soweb`](https://github.com/sowalang/soweb) | web framework, for now an MCP server where AI proposes changes and a human approves them, and a screen that updates in the browser without reloading the page |
| [`soos`](https://github.com/sowalang/soos) | small operating system, a prototype: a program to run, not a library to add |
| [`postgres`](https://github.com/sowalang/postgres) | PostgreSQL client: queries, transactions and bulk inserts |
| [`sojob`](https://github.com/sowalang/sojob) | background jobs stored in PostgreSQL, with retries |
| [`crypto`](https://github.com/sowalang/crypto) | hashes, encryption, signatures and JWT tokens, only with algorithms believed to resist quantum computers; also checks bcrypt passwords from other apps; no independent audit yet |
| [`time`](https://github.com/sowalang/time) | due dates, days between dates and time zones |
| [`pdf`](https://github.com/sowalang/pdf) | PDF files such as invoices and reports |
| [`mailer`](https://github.com/sowalang/mailer) | email with attachments, through an SMTP server |
| [`search`](https://github.com/sowalang/search) | text search that knows Polish word forms and corrects typos |
| [`iban`](https://github.com/sowalang/iban) | checks and formats bank account numbers |
| [`slownie`](https://github.com/sowalang/slownie) | numbers and amounts in Polish words |

The libraries are all at version 0.x, so their functions and types may still change. `time`, `pdf` and `sojob` need Sowa 0.3.1 or newer, and `mailer` needs 0.3.2. Code examples for each library are on [sowalang.org/libraries](https://sowalang.org/libraries), and all the repositories are at [github.com/sowalang](https://github.com/sowalang).

## Addresses in examples

In examples, docs and tests, use addresses from the `webid.pl` domain, in every [sowalang](https://github.com/sowalang) repository: `db.webid.pl`, `https://api.webid.pl`, `biuro@webid.pl`. A made-up domain such as `firma.pl` may belong to someone else.

## Documentation

The docs are in Polish for now. Compiler messages are in English. To get them in Polish, add `--lang pl` or set `SOWA_LANG=pl`.

- [Spec and code](docs/specification.md): the split into `src/` and `impl/`, permissions, and which threat each part blocks.
- [Approval](docs/approval.md): `sowa review`, `docs.lock`, CODEOWNERS and working without PRs.
- [PR descriptions](docs/pull-requests.md): what the agent shows to a human and where Sowa’s output goes.
- [Proving and testing](docs/proving-and-testing.md): `example`, `property` and `proof`, and what they won’t notice.
- [Libraries](docs/libraries.md): `sowa add` from git, and how you know nobody has swapped the library.
- [Rules and syntax](docs/design.md) and the [grammar](docs/grammar.md) on one page.
- [Compilation](docs/compilation.md): through Rust, `--native` and other targets.
- [Performance](docs/performance.md) and [how to write fast programs](docs/optimizing-programs.md).
- [Comparison with other languages](docs/comparison.md) and the [rationale](docs/rationale.md): where the decisions come from and what we rejected.
- [Compiler](compiler/README.md): all commands and options.
- [Syntax highlighting for VS Code](editors/vscode/).

## Status

Version 0.3, early stage: the syntax may still change. On every PR, CI checks and tests all the projects in [examples/](examples/README.md), as well as Doom and another game, [tasman](https://github.com/sowalang/tasman1). `sowa build` uses Rust. Faster builds without it (`--native`) work only on macOS with Apple Silicon for now.

Comments and criticism are welcome in [Issues](https://github.com/sowalang/sowa/issues).

## License

[MIT](LICENSE). Examples rewritten from other people’s programs have their own `LICENSE` file with the original license next to them.
