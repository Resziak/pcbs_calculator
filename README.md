# PCBS2 Calculator

<a href="https://pcbs2calc.jfra.eu/">
  <img src="docs/screenshot.png" alt="The calculator: CPU, GPU and RAM slots beside the estimated 3DMark scores">
</a>

Open source calculator for PC Building Simulator 2. No download needed but can be self-hosted if desired.

**Use it:** [pcbs2calc.jfra.eu](https://pcbs2calc.jfra.eu/). Nothing to install. The **Manual** page in the menu explains how to use it.

## Main features

- **3DMark benchmarks:** Time Spy, Time Spy Extreme, Port Royal and Speedway results
- **Cinebench results:** single-core and multi-core performance scores
- **Multi-GPU support:** run dual-card setups with SLI or CrossFire
- **Level restrictions for Career mode:** parts are gated by your in-game level, as in the game
- **Compatibility filtering:** you only see parts that work together
- **Build Maker:** pick a budget and a target score, and get the best-performing builds that fit, or the cheapest ones that reach it, with only RGB parts if you like
- **Will It Run:** pick the games or software, or type the needs, and get up to three whole PCs in your budget, water loop included if you want
- **Build Upgrader:** shows only the upgrades that make a real difference, all within your budget
- **Overclock planner:** stable CPU and GPU settings, with predicted temperatures and power draw, for both Free Build and Career mode
- **Accurate tuning:** RAM XMP and CPU/GPU overclocking that follow the game's own mechanics
- **Custom and modded parts:** load your own game file or mod part files for newer or modded hardware. Everything stays in your browser
- **Ten languages:** English, 中文, हिन्दी, Español, Français, العربية, Português, Русский, Deutsch and 日本語, switched from the menu without reloading. Part, program and game names stay as the game has them

## Requirements

**Online version:** internet and internet (I know, surprising).

**Local version:** Docker. Less than 10 MB of RAM idle, more when clients are downloading the website (250 MB at most, in practice you'll never reach these numbers) since it's using WebAssembly.

## Self-hosting

Needs Docker with Compose. Building needs internet once; running does not.

```bash
docker compose up -d --build
```

**Behind a reverse proxy that runs in Docker** (such as Nginx Proxy Manager): before that command, run this once so the app joins the Docker network named `proxy`, then point the proxy at `calculator:3000`. Skip it otherwise.

```bash
cp docker-compose.override.example.yml docker-compose.override.yml
```

Open http://localhost:3100. It is reachable from this machine only and restarts with Docker until you run `docker compose down`.

**Feedback:** the **Feedback** button saves each bug report or idea as one line in `feedback/feedback.jsonl`, which git ignores. Create the folder once, before starting the app, so that it can write there:

```bash
mkdir -p feedback && sudo chown 10001 feedback
```

For a push notification per report through [ntfy](https://ntfy.sh), put this in `.env` (also ignored by git) and run `docker compose up -d` again:

```bash
COMPOSE_PROFILES=notify
NTFY_URL=https://ntfy.sh/your-long-random-topic
# NTFY_TOKEN=only-if-your-ntfy-server-needs-one
```

Anyone who knows a topic on ntfy.sh can read it, and the report text passes through that server. Use a long random name, or run your own ntfy server.

**Parts data** lives in `data/pcbs2/` as JSON, generated from the game's own files. [docs/game-formulas.md](docs/game-formulas.md) says how to regenerate it and which formulas have been checked. After changing it, run `docker compose up -d --build` again. To load newer or modded parts without rebuilding, use the **Parts data** page (see the Manual); a game update that changes the score or overclock formulas still needs a new version of the app.

## Development

Needs only Docker.

```bash
scripts/cargo.sh cargo test
scripts/cargo.sh cargo clippy --workspace --all-targets -- -D warnings
scripts/cargo.sh trunk build --config crates/web/Trunk.toml
scripts/serve-dev.sh      # rebuilds and reloads on save, on port 3100; stop the app first
scripts/coverage.sh       # tests with coverage; fails under 95% of lines
```

**Checks** run on every pull request: formatting and lints, the coverage floor (`core`, `server`, `seed`; the interface is covered by browser tests in `e2e/`), a dependency audit, and a build of the image that is then started and clicked through. The Rust version is set both in the `Dockerfile` and in `.github/workflows/ci.yml`; change them together.

**Published image:** every change on `main` is pushed to `ghcr.io/resziak/pcbs_calculator` as `latest` and the commit ID. Pushing a tag such as `v1.2.0` also publishes `1.2.0` and creates a release.

```bash
docker pull ghcr.io/resziak/pcbs_calculator:latest
```

**Deploying each change:** `scripts/deploy.sh` starts the newest published image of `main`, checks that it answers, and records the result under Deployments on GitHub. It needs `gh`, `jq`, and a fine-grained token for this repository only (Contents: read, Deployments: read and write):

```bash
mkdir -p ~/.config/pcbs-deploy
(umask 077; read -rsp 'Token: ' token && echo "$token" > ~/.config/pcbs-deploy/token)
```

Then add this with `crontab -e`, using the path of your checkout. The output goes to the system log (`journalctl -t pcbs-deploy`).

```
*/5 * * * * /path/to/checkout/scripts/deploy.sh 2>&1 | logger -t pcbs-deploy
```

It only updates the image: after a change to `docker-compose.yml` or `scripts/`, run `git pull` in that checkout. There is no automatic rollback.

## Stack

Rust: Leptos (browser), axum (server), SQLite. Tailwind CSS 4.

## License

[MIT](LICENSE). It covers the code, not the data taken from the game.

## Shout outs

Took inspiration from this mod: *Calculator for PCBS and PCBS2* made by pluxury28. Felt nice but lacking in a lot of ways and they didn't seem to check issues on GitHub, so here we are.

---

Project not affiliated with the game, 3DMark nor Cinebench.
