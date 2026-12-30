# Clean Money Moves

Five clients. One of them is laundering money. Catch them before the money disappears.

Clean Money Moves is a browser game of AML investigation. You're the senior analyst, and the junior analyst has escalated five clients to you, each with a KYC card and alerts from the bank's transaction monitoring. Day by day you review real-looking transactions with only the view a real bank has, then close each client you judge innocent or file a Suspicious Activity Report on the one you think is laundering, each with a reason. You get two SARs, and the launderer cashes out on a day you don't know. Each case builds your eye for genuine red flags and for the patterns that only look suspicious. Cases come from realistic synthetic bank data with known ground truth. After every game, a debrief grades each decision and its reason, walks through how an analyst would have worked the case, and shows the whole scheme, including the hops your bank never saw.

**Status:** Phase 1 (single player) in progress, step 4 of 5: implementation, starting with scenario 28 end to end. Milestones M0 (the contract), M1 (the core flow end to end, deployed to Fly.io) and M2 (features) are done. The senior analyst game is in progress in the "Senior analyst" milestone: five escalated clients, KYC cards and alerts, and a close or SAR with a reason for each. The design is in `docs/DESIGN.md`, the plan in `docs/DECISIONS.md`, and the open work in the repository's issues, by milestone.

## Setup

**1. Dataset.** Download the HI-Small files from Kaggle's [IBM Transactions for Anti Money Laundering (AML)](https://www.kaggle.com/datasets/ealtman2019/ibm-transactions-for-anti-money-laundering-aml) into `data/raw/`:

- `HI-Small_Trans.csv`
- `HI-Small_Patterns.txt`
- `HI-Small_accounts.csv`

With the [Kaggle CLI](https://github.com/Kaggle/kaggle-api) and a configured API token:

```bash
for f in HI-Small_Trans.csv HI-Small_Patterns.txt HI-Small_accounts.csv; do kaggle datasets download ealtman2019/ibm-transactions-for-anti-money-laundering-aml -f "$f" -p data/raw --unzip; done
```

`data/` is gitignored. Never commit it.

**2. Spike environment** (Python, analysis only). This needs [uv](https://docs.astral.sh/uv/):

```bash
cd spike && uv sync
```

```bash
uv run jupyter lab
```

**3. The game.** Not playable yet. The Rust workspace builds and tests with:

```bash
cargo test --workspace
```

The API server runs on the fixture with:

```bash
mkdir -p /tmp/ftml/scenarios/fixture && cp fixtures/scenarios/fixture/v1.json /tmp/ftml/scenarios/fixture/
SCENARIOS_DIR=/tmp/ftml/scenarios DATABASE_PATH=/tmp/ftml/db.sqlite cargo run -p server
```

`PORT` (default 8080) is optional, and so is `METRICS_PORT`, which serves the host's metrics at `/metrics` (docs/DESIGN.md §6.11). The fixture is a ranked case, which a guest can't play: start the server with `TEST_ACCOUNT_TOKEN=dev`, and each `curl localhost:8080/api/v1/sessions --json '{"test_token":"dev"}'` makes a new tester's account and returns its session token. To play as it in the browser, run `localStorage.setItem("ftml.playerToken", "<token>")` in the console and reload.

The production container serves the built web app and the API from one origin. To run it on the fixture, with the database kept in `/tmp/ftml/data` across restarts:

```bash
docker build -t ftml .
docker run -p 8080:8080 -v "$PWD/fixtures/scenarios:/app/scenarios:ro" -v /tmp/ftml/data:/data ftml
```

Then open http://localhost:8080. `GET /api/v1/health` is the host's health check. Outside Docker, `WEB_DIR=web/dist` (after `npm run build` in `web/`) makes the server serve the app the same way.

**4. Deploy.** CI deploys `main` to Fly.io after CI passes (`.github/workflows/deploy.yml`), with the scenario files (`scenarios/*/v*.json`) from the private admin repository. One-time setup by the owner:

- On Fly: `fly apps create <app>`, then `fly volumes create game_data --region <region> --size 1 --app <app>` (the region matches `primary_region` in `fly.toml`), and a deploy token: `fly tokens create deploy --app <app>`.
- On the admin repository: a read-only deploy key (Settings → Deploy keys, "Allow write access" off), holding the public half of a new SSH key pair.
- On this repository, a `production` environment (Settings → Environments) limited to the `main` branch, with secrets `FLY_API_TOKEN` (the deploy token), `ADMIN_REPO_DEPLOY_KEY` (the private half of the deploy key), `ANTHROPIC_API_KEY` and `OPENROUTER_API_KEY` (the game's own key for grading reasons with Jev, with a monthly spend limit), `GOOGLE_CLIENT_SECRET` (below), `TESTER_EMAILS` (the testers' Google addresses, separated by commas) and `TEST_ACCOUNT_TOKEN` (at least 32 random characters, such as from `openssl rand -hex 32`: whoever has it can make testers' accounts), and variables `FLY_APP` (the app name) and `ADMIN_REPO` (the admin repository, `owner/name`) and `GOOGLE_CLIENT_ID`.
- On Google Cloud, for sign-in (without it the app deploys with no sign-in button): under Google Auth Platform, an External app published to production, with the app's address as home page and `<address>/privacy.html` as privacy policy, then a client of type "Web application" whose only authorized redirect URI is the app's address with a trailing slash (`https://<app>.fly.dev/`). Its client ID and secret are the two `GOOGLE_*` settings above.

Metrics (docs/DESIGN.md §6.11) are at [fly-metrics.net](https://fly-metrics.net), with a Fly login. To add the game's dashboard: Dashboards → New → Import, then paste `ops/grafana-dashboard.json`. Change that file too when the dashboard changes, since Fly doesn't promise to keep it.

Backups are Fly volume snapshots: daily, kept 14 days, and one before each deploy (`fly volumes snapshots list <volume id>`). To restore one: `fly volumes create game_data --snapshot-id <id> --region <region> --size 1 --app <app>`, destroy the machine (`fly machine destroy --force <machine id>`) and the old volume (`fly volumes destroy <old volume id>`), then run the Deploy workflow by hand, which starts a new machine on the restored volume.

## Layout

```
docs/PRD.md        full product design (source of truth)
docs/DECISIONS.md  defaults and rulings that refine the PRD
docs/ALTERNATIVES.md  options weighed against those rulings and not chosen
docs/DESIGN.md     single-player design: the senior analyst game (agreed)
crates/scenario    scenario file format: types, loading, validation
crates/game        game state machine, visibility and the player view
crates/server      axum JSON API, SQLite storage, sessions
crates/extract     CLI: HI-Small + private config → scenario data (reading, selection, disguise and the authoring stub so far)
fixtures/          hand-written fixture scenario for tests and CI
ops/               the Grafana dashboard
web/               browser app: React + Vite, API client, generated API types
spike/             throwaway Python analysis and notebooks (not part of the product)
data/raw/          HI-Small dataset (gitignored)
```

See [docs/PRD.md](docs/PRD.md) for the full design.

## Credits

Transaction data comes from IBM's AMLworld synthetic dataset, described in E. Altman et al., ["Realistic Synthetic Financial Transactions for Anti-Money Laundering Models"](https://arxiv.org/abs/2306.16424), NeurIPS 2023 Datasets & Benchmarks. See also [IBM/AML-Data](https://github.com/IBM/AML-Data). The data is published on [Kaggle](https://www.kaggle.com/datasets/ealtman2019/ibm-transactions-for-anti-money-laundering-aml) under the [Community Data License Agreement – Sharing 1.0](https://cdla.dev/sharing-1-0/); data served by the game is shared under the same licence.
