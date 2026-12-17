#!/bin/sh
set -e

# `serve` prepares the database and starts the web server. Anything else is
# passed to the application, so the same image runs `queue:work` or `migrate`.
if [ "$1" = "serve" ]; then
    twg-cms migrate --force
    twg-cms cms:install
    twg-cms sites:migrate
    exec twg-cms
fi

exec twg-cms "$@"
