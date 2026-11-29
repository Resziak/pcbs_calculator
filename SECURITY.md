# Security

## Reporting a problem

Please report it privately: on this repository, open the **Security** tab and choose **Report a vulnerability**. Do not open a public issue.

Say what you did, what happened and which commit you ran. This is a hobby project, so there is no promised response time. Only the latest version gets fixes.

## What the app does

- No accounts, no cookies, no stored user data. Settings stay in your browser.
- Game and mod files picked on the Parts data page are read in the browser and never sent to the server.
- The parts database is built into the image and opened read-only.
- The running server makes no outgoing requests.

## Self-hosting

The app has **no login and no HTTPS** of its own.

- By default it listens on `127.0.0.1:3100`, reachable from your machine only.
- To let others use it, put it behind a reverse proxy that provides HTTPS, and add authentication there if it should be private.
- Add request rate limiting there too. The server only limits the size of a request and how many build searches run at once.
- Update with `git pull && docker compose up -d --build`.
