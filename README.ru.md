<p align="center">
  <a href="README.md">English</a> · <strong>Русский</strong>
</p>

<h1 align="center">
  <img src="docs/assets/axioven.svg" width="100%" alt="Axioven"/>
</h1>

<p align="center">
  <a href="https://github.com/ktoyou/axioven/releases/tag/v1.2.0"><strong>Скачать v1.2.0</strong></a> &nbsp;·&nbsp;
  <a href="docs/reference/installation.md">Установка</a> &nbsp;·&nbsp;
  <a href="docs/reference/walkthroughs.md">Руководство</a> &nbsp;·&nbsp;
  <a href="examples">Примеры</a> &nbsp;·&nbsp;
  <a href="docs/reference/cli.md">CLI</a> &nbsp;·&nbsp;
  <a href="LICENSE">MIT</a>
</p>

**Axioven — язык программирования, в котором разработка начинается со спецификации.** Опишите в контракте, что должна делать операция. Напишите реализацию сами или поручите её ИИ-агенту. До запуска Axioven проверит типы и разрешения, а во время выполнения — результат операции. Для формального доказательства свойств можно подключить решатель.

## Когда одна копейка меняет результат

У отправителя на счёте **100,00**. У получателя — **9,50** при лимите **10,00**. Пополнить счёт ровно до лимита можно. Если перевод превысит лимит хотя бы на копейку, балансы обоих счетов не изменятся.

| Перевод | Решение | У отправителя | У получателя |
| ---: | :--- | ---: | ---: |
| 0,50 | Принят | 99,50 | 10,00 |
| 0,51 | Отклонён · `CreditLimitExceeded` | 100,00 | 9,50 |

Вот что требует [контракт перевода](examples/rejections/specs/transfer.spec.axv) при успехе. Последняя строка гарантирует, что со счёта отправителя спишут ровно столько, сколько получит адресат.

```text
    success
        sender.balance decreases by amount
        receiver.balance increases by amount
    guarantees
        sender.id remains unchanged
        receiver.id remains unchanged
        receipt.receiver.balance must not exceed limit
        sender.balance - receipt.sender.balance = receipt.receiver.balance - receiver.balance
```

Типы [`Money`, `Account` и `Receipt`](examples/rejections/specs/accounts.spec.axv) определены в самом проекте. [Реализация](examples/rejections/src/transfer.axv) вычисляет новые остатки, а контракт проверяет результат. Пример работает со снимками счетов и не переводит реальные деньги.

## Запустите пример

[macOS arm64](https://github.com/ktoyou/axioven/releases/download/v1.2.0/axioven-1.2.0-macos-arm64.tar.gz) · [Linux x86_64](https://github.com/ktoyou/axioven/releases/download/v1.2.0/axioven-1.2.0-linux-x86_64.tar.gz) · [VS Code](https://github.com/ktoyou/axioven/releases/download/v1.2.0/axioven-1.2.0.vsix) · [SHA256SUMS](https://github.com/ktoyou/axioven/releases/download/v1.2.0/SHA256SUMS)

[Проверьте контрольную сумму и распакуйте архив](docs/reference/installation.md). В распакованном каталоге выполните `export PATH="$PWD/bin:$PATH"`. Если CLI уже установлен, можно начать из корня репозитория. Сервер, решатель и учётная запись ИИ-сервиса не понадобятся.

```sh
cd examples/rejections
axioven check --with-markdown
axioven test
axioven invoke Transfer <<'JSON'
{
  "sender":   {"id": 1, "balance": "100.00"},
  "receiver": {"id": 2, "balance": "9.50"},
  "amount": "0.50",
  "limit": "10.00"
}
JSON
```

Пройдут все шесть сценариев. В JSON-ответе вы увидите `"status":"Accepted"` и два новых остатка. Повторите только блок `invoke` с суммой `"amount": "0.51"` и получите `TransferError.CreditLimitExceeded`. Такой отказ предусмотрен правилами. Нарушение гарантии приведёт к ошибке выполнения.

**Чтобы создать свой проект**, выполните эти команды в новой папке. Стартовая программа выведет `Hello, Axioven!`.

```sh
axioven new hello
cd hello
axioven run
```

## Что означает успешная проверка?

| Команда | Что вы узнаете |
| --- | --- |
| `axioven check` | Согласованы ли сигнатуры, типы и разрешённые эффекты в объявлениях и реализациях. |
| `axioven run` | Какой результат дала программа при запуске `main` и соблюдены ли условия на пройденном пути. |
| `axioven test` | Совпали ли результаты объявленных сценариев с ожиданиями. |
| `axioven verify` | Какие требования доказаны, где воспроизведено нарушение и для чего пока нет доказательства. |

Для формальной проверки контракта [установите Z3](docs/reference/installation.md#optional-capabilities). Вернитесь в `examples/rejections` и запустите проверку в строгом режиме.

```sh
axioven verify --solver z3 --strict
```

В этом примере Z3 доказал все 15 условий. Статус в отчёте — **Proven**. В строгом режиме и `Unknown`, и `Violated` завершают проверку с ошибкой. В проекте [payments](examples/payments) проходят все девять тестов, но решатель находит остаток, при котором возникает переполнение. [Границы доказательств и результаты проверок](docs/reference/readiness.md) описаны отдельно.

## От требований к работающему коду

| Файл | Кто его пишет и для чего |
| --- | --- |
| [`transfer.spec.md`](examples/rejections/specs/transfer.spec.md) | По желанию опишите назначение, поведение, логику и критерии приёмки на русском или английском. |
| [`transfer.spec.axv`](examples/rejections/specs/transfer.spec.axv) | Владелец задаёт исполняемые правила, порядок проверки причин отказа и гарантии. |
| [`transfer.axv`](examples/rejections/src/transfer.axv) | Разработчик или агент реализует операцию. |
| [`cases.spec.axv`](examples/rejections/specs/cases.spec.axv) | Исполняемые примеры фиксируют важные граничные случаи. |

Создайте [черновик на русском](docs/reference/markdown.md) командой `axioven spec init transfer --lang ru`. Заполните четыре раздела, выполните `axioven spec check` и выгрузите задание для перевода через `axioven spec translate transfer --prompt`. Агент может [предложить формальный контракт](docs/reference/translation.md). CLI запишет его только после явного утверждения владельцем. Само описание в Markdown не участвует в доказательстве.

## Что изучить дальше

- **Язык** · [Типы и контракты](specs/1.0/language.md) · [Предметные понятия](examples/verified/specs/account.spec.axv) · [Состояния платежа](examples/lifecycle) · [Обработка пакетов данных](examples/batch)
- **Инструменты** · [VS Code и отладчик](editors/vscode/README.md) · [Команды для агентов](docs/reference/agent.md) · [MCP-сервер для чтения проекта](docs/reference/agent.md#connect-an-mcp-client)
- **Сборка и интеграция** · [Нативная сборка и WASI](docs/reference/cli.md#building-a-command) · [Интерфейс C](specs/runtime/ffi.md) · [JSON и HTTP](docs/reference/application.md)
- **REST API · в разработке для 1.3** · [Сборка и запуск локального API](docs/reference/rest.md) · [Задачи и загрузка файлов](examples/rest/rest.axv)
- **Веб** · [Cookie, вход и редиректы](docs/reference/web.md) · [Пример маршрутов](examples/web/web.axv)
- **Распределённые системы** · [Учёт операций в SQLite](docs/reference/application.md#persistent-transfers) · [Kafka и RabbitMQ](docs/reference/distributed.md#kafka-and-rabbitmq) · [Компенсации в Saga](docs/reference/distributed.md#compensate-a-checkout)

Запускайте только доверенные проекты. У интерпретатора нет песочницы и ограничения времени выполнения. В веб-примере есть сессии. В демонстрационных серверах JSON и RPC нет аутентификации. Перед развёртыванием изучите [ограничения безопасности](docs/reference/security.md).

## Участие в проекте

[![CI](https://github.com/ktoyou/axioven/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/ktoyou/axioven/actions/workflows/ci.yml)

[Сборка и тесты](CONTRIBUTING.md) · [Совместимость](specs/1.0/compatibility.md) · [Обновление](docs/reference/migration.md) · [История версий](CHANGELOG.md) · [Планы](ROADMAP.md)
