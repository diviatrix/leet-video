#!/bin/sh
# Запуск команды от пользователя builder с uid/gid владельца /workspace:
# - makepkg работает только не от root;
# - файлы в смонтированном каталоге должны доставаться хосту без sudo.
set -eu

uid=$(stat -c %u /workspace)
gid=$(stat -c %g /workspace)

if [ "$uid" -eq 0 ]; then
  exec "$@"
fi

if [ "$(id -g builder)" != "$gid" ]; then
  groupmod -o -g "$gid" builder
fi
if [ "$(id -u builder)" != "$uid" ]; then
  usermod -o -u "$uid" -g "$gid" builder
fi
chown -R builder:builder /home/builder

exec setpriv --reuid="$uid" --regid="$gid" --clear-groups "$@"
