# TWG CMS

A headless CMS built on [Laravel for Rust](https://laravel.com/rust). It covers the standard site setup: users with roles and permissions, pages, menus, custom post types, ACF-style custom fields with options pages, and RankMath-style SEO, all served to a frontend through a token-secured JSON API.

## What's in it

| Area | What you get |
| --- | --- |
| Users, roles, permissions | Five built-in roles (administrator, editor, author, contributor, subscriber), custom roles, 26 capabilities, suspension. |
| Pages and post types | `page` and `post` built in. Add custom post types from the admin, hierarchical or flat, each with its own URL base and API endpoint. Drafts, pending review, private, trash. |
| Taxonomies | Categories and tags built in. Add custom taxonomies and attach them to any post types. Terms can nest and carry custom fields, edited on their own page. Each taxonomy chooses whether its terms have public pages and sets their permalink, such as `/topics/{parents}/{term}` or `/{term}`. |
| Revisions | Every save that changes an entry's content is kept (the newest 30 per entry) and can be restored from the editor. |
| Scheduling | Publish with a future date and the entry goes live by itself, within 30 seconds of that time. |
| Images | JPEG and PNG uploads get a 300 px square thumbnail and copies 480, 768, 1280 and 1920 px wide, with a ready-made `srcset`. Phone photo rotation is respected. |
| Menus | Nested menus assigned to locations. Items point at entries (title and URL resolved when read) or custom URLs, and can carry custom fields. |
| Custom fields | Field groups with location rules (and/or), 36 field types including repeater, flexible content, group, clone, gallery, relationship, and link. Options pages. Fields on users, menus, and menu items. Imports and exports ACF JSON. |
| SEO | Title and description templates, per-entry overrides, robots directives, canonical URLs, Open Graph and Twitter cards, JSON-LD schema graph, breadcrumbs, `sitemap.xml`, `robots.txt`, redirects (plain and regex, with hit counts), and a content analysis score with advice. |
| API | Bearer tokens for frontend logins and API keys with scoped abilities. Token hashes only are stored. Login is rate limited. |
| Speed | Responses are serialized once and held in memory, so a cached read does no database work (about 2 ms locally). ETags give `304`s, responses are compressed with Brotli or gzip, and every content write clears the cache and notifies frontends. |
| Forms | A drag and drop form builder with 19 field types (name, address, file upload, consent, page breaks and more), conditional logic on fields and pages, multi-page forms, validation, confirmations and notification emails with merge tags, a honeypot and timing check against spam, and entries you can read, star, search, export to CSV and delete. Pages embed a form with the `form` custom field. |
| Admin | A browser admin at `/admin` for all of the above. |
| AI assistant | An assistant on the dashboard that works the admin for you by text, voice, or handed-over files, with your choice of model provider. The same tools are open to Claude Code and other MCP clients. |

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

### Managing content over the API

The admin's own API is also available at `/api/v1/admin` for tokens with the `admin` ability (logins have it). It mirrors the admin screens: `entries` (with `revisions`), `terms`, `taxonomies`, `media`, `menus`, `post-types`, `field-groups`, `options-pages`, `seo/settings`, `seo/redirects`, `forms` (with `entries`), `users`, `roles`, `tokens`, `settings`. Run `cargo run -- route:list` for the full list.

### Forms

A frontend draws a form from its definition and posts what the visitor typed back to the CMS.

- `GET /api/v1/forms/{slug}` (an API key, like other content) returns the fields in order, each with its `page`, `conditions`, `choices`, `width` and, for `name` and `address`, its `parts`. It also has `pages`, `submit_label`, `open`, and `spam`: render a hidden input for `spam.honeypot` and send back `spam.token`. A page's `form` custom field returns the same definition inline.
- `POST /api/v1/forms/{slug}/submissions` needs no key, so a browser can post directly. Send JSON `{ "fields": { "email": "..." }, "token": "...", "website_url": "", "source_url": "..." }`, or a multipart form with `fields[name]` and uploads as `files[name][]`. It answers `201` with `data.confirmation` (`{ type: "message", message, html }` or `{ type: "redirect", url }`), or `422` with errors under `fields.{name}`, such as `fields.your_name.first`.
- `POST /api/v1/forms/{slug}/validation` with `page` checks one page of a multi-page form before the visitor moves on.

Fields the visitor could not see, because of conditional logic, are neither checked nor kept. Each visitor may send 10 submissions a minute. Uploads are kept on the private disk and downloaded from the entry in the admin. Notification emails go through `MAIL_MAILER`, which logs them until a provider is set.

### Keeping a frontend fresh

Pick whichever fits the frontend:

- **Webhook.** Set `CMS_REVALIDATE_WEBHOOK` and the CMS POSTs `{ kind, action, id, path }` there on every change, with `CMS_REVALIDATE_SECRET` as a bearer token. This suits on-demand revalidation in Next.js, Nuxt, or Astro.
- **Event stream.** Hold `GET /api/v1/events` open and react to `content.changed`.
- **WebSockets.** Set `CMS_BROADCAST=true` and `BROADCAST_CONNECTION=reverb` to also publish on the public `cms` channel for Laravel Echo. This needs a Reverb server and a queue worker.
- **ETags.** Every response carries one, so a conditional request costs a `304`.

## The AI assistant

The dashboard has an assistant that does what you ask of it: "create a post type for team members with a photo field", "draft an About page", "which entries are still drafts?". It works through the management API as the signed-in user, so it can do what that person can do in the admin and nothing more. On other screens it opens from the Assistant button in the header.

- **Who can use it.** People whose role has the "Use the AI assistant" capability (`agent.use`). Administrators have it.
- **Setting it up.** Under AI assistant in the admin, choose a provider and paste its API key. Keys are stored encrypted and never shown again. The providers are Anthropic (Claude), OpenAI, Google Gemini, xAI, Mistral, Groq, DeepSeek, OpenRouter, Ollama on your own machine, Ollama Cloud, and any server that speaks the OpenAI chat API.
- **Ollama.** Local Ollama needs no key. When the CMS runs in Docker and Ollama runs on the same computer, set the address to `http://host.docker.internal:11434`. Pick a model that supports tools.
- **Voice.** The microphone button turns speech into text for you to check and send. It uses the browser's own speech recognition, or OpenAI, Groq, or Mistral transcription if you choose one in the settings.
- **Files.** Attach or drop files onto the assistant: images and other media, CSV and other text files, and zip archives, which are unpacked on the server. The assistant can read text files and add media to the library. Files wait for a week on the private disk, and one file can be up to 64 MB (an upload up to 512 MB).
- **Deleting.** Anything that deletes waits for you to allow it, unless you turn that off in the settings.

### Connecting your own AI tools over MCP

Claude Code and other MCP clients can use the same tools from anywhere. Each person creates a key on the API keys screen with the "Connect AI tools over MCP" ability; the key works with that person's permissions and needs the `agent.use` capability.

```sh
claude mcp add --transport http twg-cms https://cms.example.com/api/mcp --header "Authorization: Bearer twg_..."
```

The server is at `POST /api/mcp` (Streamable HTTP, answering with JSON). To give a connected tool files, send each one to `/api/mcp/files` with the same key. A zip is unpacked on the server, and the tool then finds the files with `list_files`, reads them with `read_file`, and puts media in the library with `add_files_to_media`.

```sh
curl -H "Authorization: Bearer twg_..." -F file=@photos.zip https://cms.example.com/api/mcp/files
```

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
