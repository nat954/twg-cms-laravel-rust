# TWG CMS

A headless CMS built on [Laravel for Rust](https://laravel.com/rust). It covers the standard site setup: users with roles and permissions, pages, menus, custom post types, ACF-style custom fields with options pages, and RankMath-style SEO, all served to a frontend through a token-secured JSON API.

## What's in it

| Area | What you get |
| --- | --- |
| Users, roles, permissions | Five built-in roles (administrator, editor, author, contributor, subscriber), custom roles, 24 capabilities, suspension. |
| Pages and post types | `page` and `post` built in. Add custom post types from the admin, hierarchical or flat, each with its own URL base and API endpoint. Drafts, pending review, private, trash. |
| Taxonomies | Categories and tags built in. Add custom taxonomies and attach them to any post types. Terms can nest and carry custom fields, edited on their own page. Each taxonomy chooses whether its terms have public pages and sets their permalink, such as `/topics/{parents}/{term}` or `/{term}`. |
| Revisions | Every save that changes an entry's content is kept (the newest 30 per entry) and can be restored from the editor. |
| Scheduling | Publish with a future date and the entry goes live by itself, within 30 seconds of that time. |
| Images | JPEG and PNG uploads get a 300 px square thumbnail and copies 480, 768, 1280 and 1920 px wide, with a ready-made `srcset`. Phone photo rotation is respected. |
| Menus | Nested menus assigned to locations. Items point at entries (title and URL resolved when read) or custom URLs, and can carry custom fields. |
| Custom fields | Field groups with location rules (and/or), 35 field types including repeater, flexible content, group, clone, gallery, relationship, and link. Options pages. Fields on users, menus, and menu items. Imports and exports ACF JSON. |
| SEO | Title and description templates, per-entry overrides, robots directives, canonical URLs, Open Graph and Twitter cards, JSON-LD schema graph, breadcrumbs, `sitemap.xml`, `robots.txt`, redirects (plain and regex, with hit counts), and a content analysis score with advice. |
| API | Bearer tokens for frontend logins and API keys with scoped abilities. Token hashes only are stored. Login is rate limited. |
| Security | Wordfence-style login lockout: after a set number of wrong passwords within a window, the IP address, the account, or both are locked out for a set time (or until unblocked). An allowlist of addresses and networks, a lockout log with unblocking, manual blocks, and a log of failed sign-ins. Captchas (reCAPTCHA v2 and v3, Cloudflare Turnstile, hCaptcha) on the admin sign-in and verified on the server for frontend sign-ins, sign-ups, and form submissions. |
| Speed | Responses are serialized once and held in memory, so a cached read does no database work (about 2 ms locally). ETags give `304`s, responses are compressed with Brotli or gzip, and every content write clears the cache and notifies frontends. |
| Admin | A browser admin at `/admin` for all of the above. |

Not included yet: resized copies of WebP, AVIF and GIF uploads (they keep only the original), and conversion to WebP or AVIF.

## Running locally

You need Rust 1.99 or newer, Node 22 or newer, and PostgreSQL.

```shell
cp .env.example .env
cargo run -- key:generate
npm install && npm run build
cargo run -- migrate
cargo run -- cms:install --email you@example.com --password 'a-long-password' --name 'Your Name'
cargo run
```

Then sign in at <http://localhost:8000/admin>. `npm run dev` runs the server, a queue worker, and Vite together with reloading.

```shell
cargo test                                  # needs the Postgres from DATABASE_URL
cargo clippy --all-targets -- -D warnings
npm run check && npm run types:check
```

### With Docker

This needs only Docker. It builds the same image as production and runs it with Postgres, reachable from your machine alone.

1. Copy the settings, then set `POSTGRES_PASSWORD` and `CMS_ADMIN_PASSWORD` in `.env.local`:

    ```shell
    cp docker/local.env.example .env.local
    ```

2. Build, generate the key, and start:

    ```shell
    docker compose -f docker-compose.local.yml --env-file .env.local build
    docker compose -f docker-compose.local.yml --env-file .env.local run --rm --no-deps cms key:generate --show   # paste into APP_KEY
    docker compose -f docker-compose.local.yml --env-file .env.local up -d
    ```

Sign in at <http://localhost:8000/admin> with the `CMS_ADMIN_*` values from `.env.local`. Use `down` in place of `up -d` to stop it; the content stays in Docker volumes.

## The content API

Everything lives under `/api/v1`. Send a token as `Authorization: Bearer twg_...`. Create API keys in the admin under **API keys**; give a frontend key the `content:read` ability, and add `content:preview` to one that should see drafts. Set `CMS_PUBLIC_API=true` to let published content be read with no key at all.

| Request | Returns |
| --- | --- |
| `GET /site` | Site name, tagline, language, front page, post types, menu locations. |
| `GET /resolve?path=/about` | Whatever lives at a path: an entry (with fields and SEO head), a term archive, or a redirect. The one call a catch-all route needs. |
| `GET /entries/{type}` | A paginated list. Filters: `page`, `per_page`, `search`, `slug`, `parent`, `author`, `include`, `exclude`, `orderby` (`date`, `modified`, `title`, `menu_order`, `id`), `order`, `meta_key` with `meta_value`, and `taxonomy` with `term` (slugs or IDs, comma separated; child terms are included). |
| `GET /entries/{type}/{id or slug}` | One entry with its custom fields, terms and SEO head. |
| `GET /terms/{taxonomy}`, `GET /terms/{taxonomy}/{id or slug}` | Terms with their fields and published entry counts. Filters: `search`, `parent`, `hide_empty`. |
| `GET /menus`, `GET /menus/{slug or location}` | Menus with resolved links. |
| `GET /options`, `GET /options/{page}` | Options page values. |
| `GET /media/{id}` | One media item. |
| `GET /seo/sitemap`, `GET /seo/redirects` | Every indexable URL, and every active redirect, for frontends that handle these themselves. |
| `GET /events` | A server-sent event stream. Each content change arrives as a `content.changed` event. |

Add `preview=1` to see drafts, with a token whose user may read private entries.

Custom field values come back ready to render: images and files as objects with a URL, dimensions, `sizes` and `srcset`, relationships as entry summaries, repeaters and flexible content as arrays.

### Several languages

Translations are off by default. Turn them on under Settings, Languages, and list the site's languages.

- Entries, terms, and menus each have a language. Translations of one entry or term are linked to each other.
- Content in the default language keeps its addresses. Other languages live under their code, such as `/fr/about`, and the front page's translation answers at `/fr`.
- `GET /api/v1/entries/{type}` and `/terms/{taxonomy}` return the default language unless you pass `?lang=fr` or `?lang=all`.
- `GET /api/v1/menus/{location}?lang=fr` and `/site?lang=fr` return that language's menus, falling back to the default language's.
- Each entry carries `language`, `translations` (by language code), and `seo.alternates` for `hreflang` tags.

### Frontend logins

| Request | Purpose |
| --- | --- |
| `POST /auth/login` | `email`, `password`, optional `device_name`. Returns `token`, `expires_at`, and the user with their capabilities and custom fields. |
| `POST /auth/register` | `name`, `email`, `password`, `password_confirmation`. Only when sign-ups are on in Settings. |
| `GET /auth/me` | The token's user. |
| `POST /auth/logout` | Revokes the token. |

Wrong passwords here count towards the lockout under Security in the admin, like the admin's own sign-in.

### Captchas on frontend forms

When a captcha is set up under Security and "Require it on frontend sign-ins, sign-ups, and form submissions" is on, `GET /api/v1/site` returns `captcha: { provider, site_key }` (`provider` is `recaptcha_v2`, `recaptcha_v3`, `turnstile`, `hcaptcha`, or `none`). Render that provider's widget with the site key, and send its token as `captcha_token` in the body, or as an `X-Captcha-Token` header. A missing or failing token returns `422` with an error on `captcha_token`. The secret key never leaves the server.

For local testing, the providers publish always-pass keys: reCAPTCHA v2 site key `6LeIxAcTAAAAAJcZVRqyHh4yQ7cScE2tFhRMEvOrw` with secret `6LeIxAcTAAAAAGG-vFI1TnRWxMZNFuojJ4WifJWe`, and Turnstile site key `1x00000000000000000000AA` with secret `1x0000000000000000000000000000000AA`.

If a wrong key or a lockout keeps every administrator out, run `cargo run -- security:unlock` (add `--disable-captcha` to turn the captcha off, or `--ip` / `--login` to release just one).

### Managing content over the API

The admin's own API is also available at `/api/v1/admin` for tokens with the `admin` ability (logins have it). It mirrors the admin screens: `entries` (with `revisions`), `terms`, `taxonomies`, `media`, `menus`, `post-types`, `field-groups`, `options-pages`, `seo/settings`, `seo/redirects`, `users`, `roles`, `tokens`, `settings`, `security` (with `security/lockouts` and `security/login-failures`). Run `cargo run -- route:list` for the full list.

### Keeping a frontend fresh

Pick whichever fits the frontend:

- **Webhook.** Set `CMS_REVALIDATE_WEBHOOK` and the CMS POSTs `{ kind, action, id, path }` there on every change, with `CMS_REVALIDATE_SECRET` as a bearer token. This suits on-demand revalidation in Next.js, Nuxt, or Astro.
- **Event stream.** Hold `GET /api/v1/events` open and react to `content.changed`.
- **WebSockets.** Set `CMS_BROADCAST=true` and `BROADCAST_CONNECTION=reverb` to also publish on the public `cms` channel for Laravel Echo. This needs a Reverb server and a queue worker.
- **ETags.** Every response carries one, so a conditional request costs a `304`.

## Many sites on one install

One install can serve many websites. This is off by default: turn on "Run several websites from this install" under Settings on the first site. Turning it off again hides the Sites screen and the site switcher, and leaves existing sites running with their content. Each site has its own content, users, roles, settings, API keys, and media folder, and is reached on its own domains.

- The first site is the one a fresh install gives you. It answers any domain no other site claims, and its administrators manage the others under Sites in the admin.
- Add a site in the admin, over `POST /api/v1/admin/sites`, or with `twg-cms sites:create acme --domain cms.acme.com --email owner@acme.com --password ...`.
- A site's admin is at `https://{its domain}/admin` and its API at `https://{its domain}/api/v1`. A token or login from one site opens nothing on another.
- People who manage sites get a site switcher in the admin header. Picking a site signs them in there as the user with their email, creating that user as an administrator on a first visit.
- Each site lives in its own Postgres schema (`site_{slug}`) in the same database. `twg-cms sites:migrate` brings them up to date, and the container runs it on start.
- Point each domain at the container. On FlyWP, list them all in `CMS_DOMAIN`, separated by commas, so the proxy routes them and issues their certificates.
- Each site opens its own pool of database connections when it is first used, so watch Postgres's `max_connections` as the number of sites grows.

## Deploying on FlyWP

The CMS ships as one Docker image. FlyWP's nginx proxy routes a domain to any container on its Docker network that declares `VIRTUAL_HOST`, and issues the certificate named in `LETSENCRYPT_HOST`. `docker-compose.yml` sets that up alongside a Postgres container.

1. In FlyWP, create the site as a custom Docker container (or SSH to the server) and put this repository on the server.
2. Check the proxy network's name with `docker network ls`. It is usually `wordpress-sites`.
3. Configure and start:

    ```shell
    cp docker/flywp.env.example .env.production
    docker compose --env-file .env.production build
    docker compose --env-file .env.production run --rm cms key:generate --show   # paste into APP_KEY
    docker compose --env-file .env.production up -d
    ```

On each start the container runs pending migrations, makes sure the default roles, post types and taxonomies exist, creates the administrator from `CMS_ADMIN_EMAIL` and `CMS_ADMIN_PASSWORD` if that user does not exist, and then serves on port 8000. `/up` is the health check.

Uploads and logs live in the `storage` volume, and the database in the `database` volume. Back up both.

The response cache lives inside the server process, which is what makes it fast. Run one `cms` container per site. To scale past one, put a CDN in front and purge it from the revalidation webhook.

The same image runs other commands, for example rebuilding image sizes after changing them:

```shell
docker compose --env-file .env.production run --rm cms media:regenerate
```

## Configuration

Standard Laravel for Rust settings are in `.env.example`. The CMS adds:

| Variable | Purpose |
| --- | --- |
| `CMS_PUBLIC_API` | `true` lets anyone read published content without a key. |
| `CMS_FRONTEND_URL` | The frontend's address, used for canonical URLs and sitemaps. Defaults to `APP_URL`. |
| `CMS_REVALIDATE_WEBHOOK`, `CMS_REVALIDATE_SECRET` | Where to POST content changes. |
| `CMS_ADMIN_EMAIL`, `CMS_ADMIN_PASSWORD`, `CMS_ADMIN_NAME` | The administrator `cms:install` creates. |
| `CMS_TRUSTED_PROXIES` | Proxies to trust for `X-Forwarded-*`. Use `*` behind FlyWP's proxy. |
| `CMS_BROADCAST` | `true` also announces changes over WebSockets. |

## Where things are

- `src/cms/` holds the CMS itself: access control, field definitions and their sanitizing and formatting, location rules, SEO, the response cache, and live updates.
- `src/http/handlers/api/` is the content API, `src/http/handlers/admin/` the management API, and `src/http/handlers/panel/` the admin's login and shell.
- `resources/js/admin/` is the admin interface.
- `tests/` has a feature test file per area.
