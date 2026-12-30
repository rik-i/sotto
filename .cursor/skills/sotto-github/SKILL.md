---
name: sotto-github
description: >-
  GitHub для репозитория Sotto (rik-i/sotto): push/PR, issues, Projects v2 «sotto»,
  gh CLI и аутентификация. Use when the user mentions GitHub, gh, push, pull request,
  issue, project board, or work with github.com/rik-i/sotto.
---

# Sotto — GitHub

Проект локально: `/Users/roman/Documents/rik/src/sotto`. Forge — **github.com**,
репа **`rik-i/sotto`** (private). Доска — user Project **[sotto #1](https://github.com/users/rik-i/projects/1)**.

Инструмент по умолчанию: **`gh`**. Не менять `git config`; push только по явной
просьбе пользователя (как в общих правилах коммитов).

## Аутентификация

```bash
gh auth status
```

Если не залогинен:

1. PAT лежит в Obsidian: `~/Documents/rik/obsidian/vault-mac/Ai/github.md` (строка
   `ghp_…`). **Не** цитировать токен в чат, коммиты и логи.
2. Восстановить сессию:

```bash
grep -o 'ghp_[A-Za-z0-9]*' ~/Documents/rik/obsidian/vault-mac/Ai/github.md \
  | gh auth login --hostname github.com --git-protocol https --with-token
gh auth setup-git
```

SSH на GitHub у этого Mac **не** настроен (`git@github.com` → publickey denied). Remote:
`https://github.com/rik-i/sotto.git`.

Проверка привязки репы к проекту:

```bash
gh repo view rik-i/sotto --json projectsV2,url,visibility
gh project view 1 --owner rik-i
```

## Коммиты

Стиль из истории: `feat(NN): краткое описание` или `feat: …` / `fix: …`. Номер в
скобках — этап/тикет, если пользователь его называет.

## Push

Из корня репо, ветка по умолчанию `main`:

```bash
cd /Users/roman/Documents/rik/src/sotto
git status
git push -u origin HEAD   # первый push ветки
git push                   # дальше
```

## Pull request

Перед PR: `git status`, `git diff main...HEAD`, убедиться что ветка на `origin`.

```bash
git push -u origin HEAD
gh pr create --title "feat(11): …" --body "$(cat <<'EOF'
## Summary
…

## Test plan
- [ ] …
EOF
)"
```

Список / просмотр / CI:

```bash
gh pr list
gh pr view <n> --web
gh pr checks <n>
gh run list --branch "$(git branch --show-current)" --limit 5
gh run view <run-id> --log-failed
```

Смерж — только по явной просьбе: `gh pr merge <n> --squash` (или `--merge` / `--rebase`,
как попросит пользователь).

## Issues и Project

Создать issue и сразу положить на доску:

```bash
gh issue create --title "…" --body "…"
# URL из вывода команды:
gh project item-add 1 --owner rik-i --url https://github.com/rik-i/sotto/issues/<n>
```

Или issue с телом из файла: `gh issue create --title "…" --body-file /tmp/issue.md`.

Статус на доске меняется в UI или через `gh project item-edit` (нужен item-id из
`gh project item-list 1 --owner rik-i --format json`).

В проекте также привязан `rik-i/python-an` — новые issues для Sotto создавать только
в **`rik-i/sotto`**, не путать репозитории.

## Быстрые ссылки

| Что | URL |
|-----|-----|
| Репа | https://github.com/rik-i/sotto |
| Project | https://github.com/users/rik-i/projects/1 |
| Новый issue | https://github.com/rik-i/sotto/issues/new |
| Actions | https://github.com/rik-i/sotto/actions |

## Ограничения

- Репа **private**, проект **public** — на доске не светить секреты и токены.
- PAT в Obsidian — ротация при утечке; не дублировать в `.env` репозитория.
- `force push` на `main` — только если пользователь явно попросил.