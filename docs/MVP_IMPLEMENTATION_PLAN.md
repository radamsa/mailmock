# MVP_IMPLEMENTATION_PLAN.md

# MailMock — план реализации MVP

## 1. Назначение документа

Этот документ является пошаговым планом разработки MVP проекта **MailMock** — отладочного mail/calendar сервера, предназначенного для тестирования и отладки почтовых и календарных клиентов.

MailMock должен поддерживать:

* SMTP;
* IMAP;
* POP3;
* CalDAV;
* TLS;
* аутентификацию;
* современную UTF-8 обработку;
* внутреннюю доставку сообщений;
* файловое persistent storage;
* debug API;
* fault injection;
* protocol transcript logging;
* интеграционные и interoperability-тесты.

Сервер не является production MTA/MDA и не должен выполнять внешнюю доставку почты.

Основной сценарий:

```text
Client
  |
  +-- SMTP
  +-- IMAP
  +-- POP3
  +-- CalDAV
  |
  v
MailMock
  |
  +-- Core
  +-- Authentication
  +-- Event Bus
  |
  +-- MailStore
  +-- CalendarStore
          |
          v
      Filesystem
```

---

# 2. Основные ограничения

## 2.1 Язык

Единственный язык реализации:

```text
Rust
```

Минимальная версия Rust должна быть зафиксирована в `rust-toolchain.toml`.

Рекомендуется использовать stable toolchain.

---

## 2.2 Хранилище

Запрещено использование:

* PostgreSQL;
* SQLite;
* RocksDB;
* sled;
* Redis;
* embedded database;
* любого внешнего database server.

Persistent state хранится только в обычных файлах файловой системы.

Разрешены:

* `.toml`;
* `.json`;
* `.eml`;
* `.ics`;
* текстовые журналы;
* бинарные файлы, если они действительно необходимы.

---

## 2.3 Архитектурный принцип

Источник истины:

```text
Filesystem
```

Runtime state:

```text
RAM
```

Runtime state должен быть полностью восстанавливаемым после перезапуска процесса.

---

## 2.4 Протоколы

Протокольные handlers не должны обращаться непосредственно к filesystem.

Правильная зависимость:

```text
SMTP ─────┐
IMAP ─────┤
POP3 ─────┤
CalDAV ───┤
Debug API ┘
     |
     v
   Core
     |
     v
 Storage Traits
     |
     v
Filesystem Storage
```

---

# 3. Нормативный baseline

Основной нормативный baseline MVP:

## IMAP

* RFC 9051 — IMAP4rev2
* RFC 7162 — CONDSTORE/QRESYNC
* RFC 4315 — UIDPLUS
* RFC 5161 — ENABLE
* RFC 4978 — COMPRESS

Дополнительные compatibility features должны фиксироваться в `docs/protocol-matrix.md`.

## SMTP

* RFC 5321 — SMTP
* RFC 6409 — Message Submission
* RFC 4954 — SMTP AUTH
* RFC 3461 — DSN
* RFC 6531 — SMTPUTF8
* RFC 3030 — CHUNKING/BINARYMIME
* RFC 8314 — TLS for mail access/submission

## POP3

* RFC 1939 — POP3
* RFC 5034 — POP3 AUTH
* TLS-related POP3 specifications

## CalDAV/WebDAV

* RFC 4791 — CalDAV
* RFC 4918 — WebDAV
* RFC 5545 — iCalendar
* RFC 6578 — WebDAV Synchronization
* RFC 6638 — CalDAV Scheduling
* RFC 7809 — CalDAV Time Zones
* RFC 6764 — CalDAV service discovery

---

# 4. Итоговая структура repository

```text
mailmock/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── rustfmt.toml
├── clippy.toml
├── LICENSE
├── README.md
│
├── crates/
│   ├── mailmock/
│   ├── core/
│   ├── storage/
│   ├── auth/
│   ├── protocol/
│   ├── smtp/
│   ├── imap/
│   ├── pop3/
│   ├── webdav/
│   ├── caldav/
│   ├── debug-api/
│   └── testkit/
│
├── tests/
│   ├── smtp/
│   ├── imap/
│   ├── pop3/
│   ├── caldav/
│   ├── integration/
│   └── recovery/
│
├── config/
│   └── mailmock.example.toml
│
├── cert/
│   └── README.md
│
├── docs/
│   ├── architecture.md
│   ├── storage.md
│   ├── protocol-matrix.md
│   ├── rfc-baseline.md
│   └── development.md
│
└── examples/
    └── test-data/
```

---

# 5. Workspace crates

## 5.1 `core`

Содержит:

* domain model;
* storage traits;
* application services;
* events;
* common errors;
* protocol-independent business rules.

Не содержит:

* Tokio listener code;
* IMAP parser;
* SMTP parser;
* HTTP routing;
* direct filesystem access.

---

## 5.2 `storage`

Содержит реализацию filesystem storage.

Основные компоненты:

```text
FilesystemMailStore
FilesystemCalendarStore
FilesystemUserStore
MailboxRuntimeRegistry
MetadataRepository
ChangeLogRepository
```

---

## 5.3 `auth`

Содержит:

* user lookup;
* password verification;
* AUTH mechanisms;
* authentication session state.

---

## 5.4 `protocol`

Содержит общие:

* parser primitives;
* line reader;
* literal reader;
* sequence sets;
* date parsing;
* common protocol utilities.

---

## 5.5 `smtp`

Полностью изолированный SMTP stack.

---

## 5.6 `imap`

Полностью изолированный IMAP stack.

---

## 5.7 `pop3`

Полностью изолированный POP3 stack.

---

## 5.8 `webdav`

Общий WebDAV/HTTP слой.

---

## 5.9 `caldav`

CalDAV-specific logic.

---

## 5.10 `debug-api`

Debug HTTP API.

---

## 5.11 `testkit`

Внутренние тестовые клиенты:

```text
SmtpTestClient
ImapTestClient
Pop3TestClient
CalDavTestClient
```

---

# 6. Общие правила coding-agent

При реализации каждой задачи агент должен:

1. Не изменять архитектурные границы без необходимости.
2. Не создавать скрытого persistent state.
3. Не использовать БД.
4. Не добавлять protocol-specific зависимости в `core`.
5. Добавлять unit tests для новых компонентов.
6. Добавлять integration tests для новых protocol features.
7. Не рекламировать в `CAPABILITY`/`EHLO`/`CAPA` возможности, которые реально не реализованы.
8. Ошибки протокола не должны приводить к panic.
9. Никакие client-supplied данные не должны использоваться для формирования произвольных filesystem paths без нормализации и валидации.
10. Persistent writes должны быть безопасными при crash.
11. Все публичные API должны иметь rustdoc для non-obvious behavior.
12. `cargo fmt`, `cargo clippy --all-targets --all-features -- -D warnings` и `cargo test --workspace` должны проходить.

---

# 7. Phase 01 — Project Bootstrap

## Task 01.1 — Create workspace

Создать Cargo workspace.

### Результат

Рабочий repository:

```bash
cargo check --workspace
```

должен успешно выполняться.

### Definition of Done

* workspace существует;
* все crate dependencies разрешаются;
* CI может выполнить `cargo check`.

---

## Task 01.2 — Configure toolchain

Создать:

```text
rust-toolchain.toml
rustfmt.toml
clippy.toml
```

Зафиксировать stable Rust.

### Definition of Done

Любой разработчик получает одинаковый базовый toolchain.

---

## Task 01.3 — Logging

Использовать:

```text
tracing
tracing-subscriber
```

Добавить:

```rust
tracing::info!
tracing::warn!
tracing::error!
tracing::debug!
```

### Definition of Done

Запуск:

```bash
mailmock start
```

даёт структурированный log output.

---

# 8. Phase 02 — Configuration

## Task 02.1 — Config model

Создать:

```rust
struct Config
struct ServerConfig
struct NetworkConfig
struct TlsConfig
struct AuthConfig
struct DebugConfig
```

---

## Task 02.2 — TOML loading

Основной конфиг:

```text
mailmock.toml
```

Поддержать:

```bash
mailmock start --config mailmock.toml
```

---

## Task 02.3 — Validation

Проверять:

* обязательные поля;
* существование data directory;
* корректность listeners;
* отсутствие конфликтующих ports;
* TLS certificate/key;
* допустимые authentication modes.

### Definition of Done

Некорректная конфигурация должна завершать запуск с понятным сообщением.

---

# 9. Phase 03 — Domain Model

## Task 03.1 — Account

Создать:

```rust
struct AccountId
```

Правила:

```text
local-part + domain
```

---

## Task 03.2 — Mailbox

```rust
struct MailboxId
struct MailboxInfo
```

---

## Task 03.3 — Message

```rust
struct MessageId
struct MessageUid
struct StoredMessage
struct MessageMetadata
```

---

## Task 03.4 — Flags

```rust
enum SystemFlag
struct MessageFlags
```

Поддержать:

```text
\Seen
\Answered
\Flagged
\Deleted
\Draft
```

---

## Task 03.5 — Calendar domain model

Создать:

```rust
struct CalendarId
struct CalendarResourceId
struct CalendarInfo
struct CalendarResource
```

---

# 10. Phase 04 — Core Storage Traits

## Task 04.1 — MailStore

Реализовать trait:

```rust
#[async_trait]
pub trait MailStore {
    async fn list_mailboxes(...);
    async fn create_mailbox(...);
    async fn delete_mailbox(...);
    async fn rename_mailbox(...);
    async fn get_mailbox(...);
    async fn append(...);
    async fn fetch(...);
    async fn update_flags(...);
    async fn search(...);
    async fn copy(...);
    async fn move_message(...);
    async fn expunge(...);
}
```

---

## Task 04.2 — CalendarStore

```rust
#[async_trait]
pub trait CalendarStore {
    async fn list_calendars(...);
    async fn create_calendar(...);
    async fn delete_calendar(...);
    async fn get_resource(...);
    async fn put_resource(...);
    async fn delete_resource(...);
    async fn query(...);
    async fn changes_since(...);
}
```

---

## Task 04.3 — UserStore

```rust
#[async_trait]
pub trait UserStore {
    async fn get_user(...);
    async fn list_users(...);
    async fn create_user(...);
    async fn delete_user(...);
}
```

---

# 11. Phase 05 — Filesystem Storage

## Task 05.1 — Directory layout

Реализовать:

```text
data/
├── domains/
│   └── example.com/
│       └── users/
│           └── alice/
│               ├── user.toml
│               ├── mail/
│               └── calendars/
└── indexes/
```

---

## Task 05.2 — Path abstraction

Создать:

```rust
struct StoragePathResolver
```

Он должен единолично отвечать за построение paths.

Запрещено:

```rust
format!("{}/{}", ...)
```

в protocol crates.

---

## Task 05.3 — Path sanitization

Проверить:

* traversal;
* `..`;
* absolute paths;
* invalid mailbox names;
* invalid resource names.

### Definition of Done

Никакой пользовательский input не может выйти за пределы storage root.

---

# 12. Phase 06 — Mailbox Persistence

## Task 06.1 — mailbox.toml

Формат:

```toml
uid_validity = 123
next_uid = 1
highest_modseq = 0
```

---

## Task 06.2 — Message files

Хранить:

```text
messages/00000001.eml
```

---

## Task 06.3 — Message metadata

Хранить:

```text
metadata/00000001.json
```

---

## Task 06.4 — Change log

Создать:

```text
changes/
```

---

# 13. Phase 07 — Atomic persistence

## Task 07.1 — Atomic write abstraction

Создать:

```rust
trait AtomicFileWriter
```

Алгоритм:

```text
write temp
flush
sync
rename
```

---

## Task 07.2 — Message append transaction

Последовательность:

```text
receive
  ↓
temporary file
  ↓
fsync
  ↓
allocate UID
  ↓
write metadata
  ↓
commit
  ↓
publish event
```

---

## Task 07.3 — Recovery tests

Имитировать:

* crash before metadata;
* crash after metadata;
* orphan temporary file;
* orphan metadata.

---

# 14. Phase 08 — Runtime Mailbox Registry

Создать:

```rust
struct MailboxRuntime {
    state: RwLock<MailboxState>,
    events: broadcast::Sender<MailboxEvent>,
}
```

Создать:

```rust
MailboxRuntimeRegistry
```

Гарантировать единственный runtime instance для mailbox.

---

# 15. Phase 09 — Event Bus

Определить:

```rust
enum MailEvent {
    MessageAdded {
        mailbox: MailboxId,
        uid: MessageUid,
    },

    MessageFlagsChanged {
        mailbox: MailboxId,
        uid: MessageUid,
    },

    MessageExpunged {
        mailbox: MailboxId,
        uid: MessageUid,
    },

    MailboxChanged {
        mailbox: MailboxId,
    },
}
```

Создать publisher/subscriber API.

### Definition of Done

SMTP может публиковать:

```text
MessageAdded
```

IMAP способен подписываться на него.

---

# 16. Phase 10 — Users and Authentication

## Task 10.1 — User files

```text
user.toml
```

Пример:

```toml
enabled = true
password_hash = "..."
```

---

## Task 10.2 — Password verification

Пароли не хранить открытым текстом в production-like mode.

---

## Task 10.3 — Authentication abstraction

Создать:

```rust
trait Authenticator
```

---

## Task 10.4 — AUTH mechanisms

MVP:

```text
PLAIN
LOGIN
```

Архитектура должна допускать:

```text
SCRAM-SHA-256
XOAUTH2
EXTERNAL
```

без изменения protocol state machines.

---

# 17. Phase 11 — TLS

## Task 11.1 — TLS loader

Создать:

```rust
TlsConfig
TlsContext
```

---

## Task 11.2 — Explicit TLS

Поддержать:

```text
IMAP STARTTLS
POP3 STLS
SMTP STARTTLS
```

---

## Task 11.3 — Implicit TLS

Поддержать:

```text
993
995
465
HTTPS
```

---

## Task 11.4 — Certificate generation helper

Добавить development utility:

```bash
mailmock cert generate
```

Результат:

```text
cert/server.crt
cert/server.key
```

---

# 18. Phase 12 — Protocol Transport Layer

Создать общий transport abstraction:

```rust
trait AsyncTransport
```

Реализовать:

```text
plain TCP
TLS TCP
```

Transport должен знать:

* чтение bytes;
* запись bytes;
* shutdown;
* peer address.

Protocol crate не должен знать, используется TCP или TLS.

---

# 19. Phase 13 — SMTP parser

Создать:

```rust
enum SmtpCommand
```

Поддержать:

```text
HELO
EHLO
MAIL
RCPT
DATA
RSET
NOOP
HELP
QUIT
AUTH
STARTTLS
```

Parser должен:

```text
bytes → command AST
```

и не должен выполнять command.

---

# 20. Phase 14 — SMTP state machine

```rust
enum SmtpState {
    Connected,
    Greeted,
    Authenticated,
    MailTransaction,
}
```

Сессия должна валидировать команды согласно текущему state.

---

# 21. Phase 15 — SMTP delivery

После завершения `DATA`:

```text
parse recipients
  ↓
resolve local accounts
  ↓
append to recipients' INBOX
  ↓
publish MessageAdded
  ↓
250 response
```

Внешние recipients:

```text
recipient@external-domain
```

должны отклоняться.

---

# 22. Phase 16 — SMTP ESMTP extensions

Реализовать:

```text
SIZE
8BITMIME
PIPELINING
SMTPUTF8
ENHANCEDSTATUSCODES
```

Затем:

```text
DSN
CHUNKING
BINARYMIME
```

Не рекламировать extension до прохождения соответствующего integration test.

---

# 23. Phase 17 — SMTP Submission

Добавить:

```text
587
465
```

Политику:

```text
587 -> AUTH
465 -> TLS + AUTH
```

25 — configurable.

---

# 24. Phase 18 — SMTP Tests

Минимум:

```text
EHLO
AUTH
MAIL
RCPT
DATA
RSET
QUIT
STARTTLS
SMTPUTF8
MULTIPLE RCPT
```

Дополнительно:

```text
PIPELINING
BDAT
DSN
oversized message
invalid sequence
temporary failure
connection close during DATA
```

---

# 25. Phase 19 — POP3 parser

Создать:

```rust
enum Pop3Command
```

Поддержать:

```text
USER
PASS
STAT
LIST
UIDL
RETR
TOP
DELE
RSET
NOOP
CAPA
STLS
AUTH
QUIT
```

---

# 26. Phase 20 — POP3 state machine

Состояния:

```text
Authorization
Transaction
Update
```

Команды должны быть разрешены только в соответствующем state.

---

# 27. Phase 21 — POP3 semantics

`DELE` только помечает message.

Физический delete:

```text
QUIT
```

→ commit.

`RSET` снимает все delete marks текущей сессии.

---

# 28. Phase 22 — POP3 integration

Тест:

```text
SMTP
  ↓
Bob INBOX
  ↓
POP3 USER/PASS
  ↓
STAT
  ↓
LIST
  ↓
RETR
```

Затем:

```text
DELE
QUIT
restart
STAT
```

---

# 29. Phase 23 — IMAP lexer

Реализовать токены:

```text
Atom
Number
QuotedString
Literal
LiteralPlus
ListStart
ListEnd
Asterisk
Nil
Tag
SequenceSet
```

Особое внимание:

```text
{123}
{123+}
```

---

# 30. Phase 24 — IMAP parser

Создать:

```rust
enum ImapCommand
```

Базовые commands:

```text
CAPABILITY
NOOP
LOGOUT
STARTTLS
LOGIN
AUTHENTICATE
LIST
LSUB
NAMESPACE
STATUS
SELECT
EXAMINE
CREATE
DELETE
RENAME
APPEND
FETCH
STORE
SEARCH
COPY
MOVE
EXPUNGE
```

---

# 31. Phase 25 — IMAP session state

```rust
enum ImapSessionState {
    NotAuthenticated,
    Authenticated,
    Selected {
        mailbox: MailboxId,
        readonly: bool,
    },
}
```

---

# 32. Phase 26 — IMAP basic commands

Реализовать:

```text
CAPABILITY
NOOP
LOGOUT
LOGIN
AUTHENTICATE
LIST
LSUB
NAMESPACE
STATUS
SELECT
EXAMINE
CREATE
DELETE
RENAME
```

---

# 33. Phase 27 — IMAP FETCH

Поддержать:

```text
FLAGS
UID
RFC822.SIZE
INTERNALDATE
ENVELOPE
BODY
BODYSTRUCTURE
RFC822
RFC822.HEADER
RFC822.TEXT
BODY[]
BODY.PEEK[]
```

Затем:

```text
BODY[HEADER]
BODY[TEXT]
BODY[MIME]
partial fetch
```

---

# 34. Phase 28 — MIME subsystem

Реализовать отдельный MIME service.

Он должен уметь:

```text
parse headers
parse multipart
identify content type
identify charset
identify encoding
produce body structure
extract MIME part
```

Исходный `.eml` не изменяется при FETCH.

---

# 35. Phase 29 — IMAP STORE

Поддержать:

```text
FLAGS
+FLAGS
-FLAGS
```

и:

```text
FLAGS.SILENT
+FLAGS.SILENT
-FLAGS.SILENT
```

---

# 36. Phase 30 — IMAP SEARCH

Поддержать базовые search keys:

```text
ALL
SEEN
UNSEEN
ANSWERED
UNANSWERED
DELETED
UNDELETED
FLAGGED
UNFLAGGED
DRAFT
UNDRAFT
FROM
TO
CC
BCC
SUBJECT
BODY
TEXT
BEFORE
SINCE
ON
LARGER
SMALLER
UID
NOT
OR
```

На MVP допустим linear scan.

---

# 37. Phase 31 — IMAP APPEND

Поддержать:

```text
APPEND mailbox
APPEND mailbox flags
APPEND mailbox date
```

Последовательность:

```text
literal
  ↓
message parse
  ↓
MailStore.append
  ↓
UID
  ↓
APPENDUID
```

---

# 38. Phase 32 — IMAP UID

Реализовать:

```text
UID FETCH
UID STORE
UID SEARCH
UID COPY
UID MOVE
UID EXPUNGE
UID APPEND
```

---

# 39. Phase 33 — UIDPLUS

Поддержать responses:

```text
APPENDUID
COPYUID
```

Сохранять mapping source UID → destination UID.

---

# 40. Phase 34 — IMAP MOVE

Реализовать:

```text
MOVE
UID MOVE
```

Корректно отражать source `EXPUNGE`.

---

# 41. Phase 35 — MODSEQ

Расширить metadata:

```json
{
  "uid": 42,
  "modseq": 17
}
```

Mailbox state:

```toml
highest_modseq = 17
```

Каждое состояние-changing operation увеличивает MODSEQ.

---

# 42. Phase 36 — Change log

Создать:

```text
changes/
    00000001.json
    00000002.json
```

Operations:

```text
flags
expunge
append
```

---

# 43. Phase 37 — CONDSTORE

Реализовать:

```text
HIGHESTMODSEQ
MODSEQ
CHANGEDSINCE
UNCHANGEDSINCE
```

Integration test должен проверять:

```text
client A
  ↓
disconnect
  ↓
client B STORE
  ↓
client A reconnect
  ↓
CHANGEDSINCE
```

---

# 44. Phase 38 — QRESYNC

Реализовать:

```text
ENABLE QRESYNC
SELECT ... (QRESYNC ...)
VANISHED
```

Тест должен покрывать:

```text
initial sync
offline state
flags changed
message expunged
reconnect
resync
```

---

# 45. Phase 39 — IMAP IDLE

При:

```text
IDLE
```

session subscribes to mailbox events.

При:

```text
MessageAdded
```

отправлять:

```text
* n EXISTS
```

При flag update — соответствующий unsolicited response.

`DONE` завершает IDLE.

---

# 46. Phase 40 — IMAP advanced extensions

После базовой совместимости реализовать:

```text
ENABLE
SPECIAL-USE
LIST-EXTENDED
STATUS=SIZE
COMPRESS
```

Каждая extension должна иметь:

* parser support;
* state support;
* response support;
* capability advertisement;
* tests.

---

# 47. Phase 41 — IMAP interoperability

Минимальный набор клиентов:

```text
Thunderbird
Evolution
KMail
```

Обязательно проверить:

```text
account setup
login
folder discovery
new mail notification
read/unread
delete
move
search
sync after restart
```

---

# 48. Phase 42 — HTTP server

Создать общий HTTP server для:

```text
CalDAV
Debug API
```

Server должен поддерживать:

```text
HTTP
HTTPS
```

---

# 49. Phase 43 — HTTP authentication

Использовать общую auth subsystem.

Для MVP:

```text
Basic authentication over TLS
```

Auth identity должна преобразовываться в:

```rust
AccountId
```

---

# 50. Phase 44 — WebDAV layer

Поддержать:

```text
OPTIONS
GET
PUT
DELETE
PROPFIND
MKCOL
PROPPATCH
REPORT
```

WebDAV handlers не должны знать о filesystem layout.

---

# 51. Phase 45 — Calendar storage

Создать:

```text
calendars/
└── alice/
    └── personal/
        ├── collection.toml
        ├── event-001.ics
        └── changes/
```

---

# 52. Phase 46 — iCalendar parser

Поддержать как минимум:

```text
VCALENDAR
VEVENT
VTODO
VTIMEZONE
```

Properties:

```text
UID
DTSTAMP
DTSTART
DTEND
DURATION
SUMMARY
DESCRIPTION
LOCATION
STATUS
CLASS
RRULE
RDATE
EXDATE
RECURRENCE-ID
SEQUENCE
ORGANIZER
ATTENDEE
```

---

# 53. Phase 47 — CalDAV discovery

Реализовать:

```text
/.well-known/caldav
```

Principal discovery.

Calendar home discovery.

---

# 54. Phase 48 — CalDAV collections

Поддержать:

```text
MKCALENDAR
PROPFIND
GET
PUT
DELETE
```

Calendar collection должен сообщать:

```text
display name
supported components
timezone
resource types
```

---

# 55. Phase 49 — ETag

Каждый resource должен иметь:

```text
ETag
```

Рекомендуемый MVP:

```text
SHA-256(resource bytes)
```

Поддержать:

```text
If-Match
If-None-Match
```

---

# 56. Phase 50 — CalDAV REPORT

Поддержать:

```text
calendar-query
calendar-multiget
```

---

# 57. Phase 51 — WebDAV synchronization

Реализовать:

```text
sync-token
DAV:sync-collection
```

Изменения регистрировать:

```text
added
modified
deleted
```

---

# 58. Phase 52 — CalDAV scheduling

Поддержать базовые сценарии:

```text
ORGANIZER
ATTENDEE
REQUEST
REPLY
CANCEL
```

Внутреннее представление:

```text
SchedulingEngine
       |
       +-- CalendarStore
       |
       +-- MailStore
```

---

# 59. Phase 53 — Mail/Calendar integration

Сценарий:

```text
Alice creates event
        |
        v
CalendarStore
        |
        v
SchedulingEngine
        |
        +----> Bob calendar
        |
        +----> scheduling message
```

Все получатели должны быть локальными users.

---

# 60. Phase 54 — Debug API

Base path:

```text
/__debug__/
```

Endpoints:

```text
GET  /__debug__/status
GET  /__debug__/users
GET  /__debug__/sessions
GET  /__debug__/mailboxes/{account}
GET  /__debug__/messages/{account}/{mailbox}
GET  /__debug__/message/{id}

POST /__debug__/deliver
POST /__debug__/seed
POST /__debug__/reset

GET  /__debug__/faults
PUT  /__debug__/faults
```

---

# 61. Phase 55 — Debug delivery

Endpoint:

```http
POST /__debug__/deliver
```

Пример:

```json
{
  "from": "system@example.com",
  "to": ["alice@example.com"],
  "subject": "Test",
  "body": "Hello"
}
```

Это bypass SMTP и напрямую вызывает Core delivery service.

---

# 62. Phase 56 — Seed/reset

Команды:

```text
POST /__debug__/seed
POST /__debug__/reset
```

Seed должен позволять создавать:

* users;
* mailboxes;
* messages;
* calendars;
* events.

---

# 63. Phase 57 — Session registry

Создать:

```rust
struct SessionInfo {
    id: Uuid,
    protocol: Protocol,
    remote_addr: SocketAddr,
    account: Option<AccountId>,
    state: SessionState,
    connected_at: DateTime<Utc>,
}
```

Хранить runtime-only.

---

# 64. Phase 58 — Protocol transcript

Для каждой session логировать:

```text
timestamp
session
protocol
direction
payload
```

Пример:

```text
session=42 protocol=imap direction=client
A001 SELECT INBOX

session=42 protocol=imap direction=server
* 12 EXISTS
```

Пароли должны маскироваться.

---

# 65. Phase 59 — Fault injection

Поддержать:

```text
artificial delay
connection drop
temporary SMTP error
protocol error injection
```

Configuration:

```toml
[faults]
smtp_delay_ms = 0
imap_delay_ms = 0
pop3_delay_ms = 0
caldav_delay_ms = 0

connection_drop_probability = 0.0
temporary_error_probability = 0.0
```

---

# 66. Phase 60 — Testkit

Создать protocol test clients:

```text
SmtpTestClient
ImapTestClient
Pop3TestClient
CalDavTestClient
```

API должен быть ориентирован на integration tests, а не на универсальную production client library.

---

# 67. Phase 61 — SMTP integration tests

Тесты:

```text
SMTP -> INBOX
SMTP -> multiple recipients
SMTP -> self
AUTH
STARTTLS
SMTPUTF8
BDAT
DSN
invalid command
invalid recipient
oversized message
connection interruption
```

---

# 68. Phase 62 — POP3 integration tests

Проверить:

```text
USER/PASS
STAT
LIST
UIDL
RETR
TOP
DELE
RSET
QUIT
STLS
AUTH
CAPA
```

---

# 69. Phase 63 — IMAP integration tests

Проверить:

```text
LOGIN
AUTHENTICATE
LIST
SELECT
FETCH
STORE
SEARCH
APPEND
COPY
MOVE
EXPUNGE
UID
IDLE
```

---

# 70. Phase 64 — IMAP synchronization tests

Проверить:

```text
CONDSTORE
QRESYNC
MODSEQ
VANISHED
UIDPLUS
```

Сценарий должен работать после process restart.

---

# 71. Phase 65 — CalDAV integration tests

Проверить:

```text
OPTIONS
PROPFIND
MKCALENDAR
PUT
GET
DELETE
REPORT
ETag
sync-token
```

---

# 72. Phase 66 — Cross-protocol tests

## Test A

```text
SMTP send
   ↓
IMAP receive
```

## Test B

```text
SMTP send
   ↓
POP3 receive
```

## Test C

```text
IMAP IDLE
   ↓
SMTP send
   ↓
EXISTS notification
```

## Test D

```text
CalDAV PUT
   ↓
CalDAV GET
```

## Test E

```text
CalDAV scheduling
   ↓
MailStore
```

---

# 73. Phase 67 — Crash/recovery

Тестировать process termination в следующих точках:

```text
during message write
after message fsync
before metadata commit
after metadata commit
during UID allocation
during change log write
during calendar PUT
```

После restart выполнять:

```bash
mailmock verify
```

---

# 74. Phase 68 — Storage verifier

CLI:

```bash
mailmock verify
```

Проверяет:

```text
duplicate UID
broken metadata
missing EML
orphan metadata
broken mailbox.toml
invalid MODSEQ
broken change log
invalid calendar resources
invalid sync state
```

Exit codes:

```text
0 = valid
1 = warnings
2 = corruption
```

---

# 75. Phase 69 — Storage repair

CLI:

```bash
mailmock repair
```

Допустимые операции:

```text
rebuild metadata
remove orphan metadata
rebuild indexes
rebuild change log if possible
repair mailbox counters
repair calendar sync state
```

Repair никогда не должен удалять user data без explicit flag.

---

# 76. Phase 70 — Indexing

После полной correctness реализации добавить optional indexes.

Пример:

```text
indexes/
├── subject/
├── from/
├── to/
└── date/
```

Индексы являются:

```text
derived state
```

и должны полностью восстанавливаться.

---

# 77. Phase 71 — CLI

Обязательные команды:

```bash
mailmock start
mailmock version
mailmock verify
mailmock repair

mailmock user add
mailmock user remove
mailmock user list

mailmock mailbox list

mailmock cert generate
```

---

# 78. Phase 72 — Example configuration

Создать:

```text
config/mailmock.example.toml
```

Пример:

```toml
[server]
hostname = "mailmock.local"

[data]
root = "./data"

[imap]
enabled = true
bind = "127.0.0.1"
port = 143
tls_port = 993

[pop3]
enabled = true
bind = "127.0.0.1"
port = 110
tls_port = 995

[smtp]
enabled = true
bind = "127.0.0.1"
port = 25
submission_port = 587
tls_port = 465

[caldav]
enabled = true
bind = "127.0.0.1"
port = 8080
tls_port = 8443

[auth]
allow_plain = false

[debug]
protocol_transcript = true
```

---

# 79. Phase 73 — Docker

Добавить:

```text
Dockerfile
docker-compose.yml
```

Storage должен монтироваться:

```yaml
volumes:
  - ./data:/data
```

Container должен запускаться без database dependency.

---

# 80. Phase 74 — CI

CI должен выполнять:

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
```

Дополнительно:

```bash
cargo test --release --workspace
```

---

# 81. Phase 75 — Interoperability validation

Минимально проверить реальные clients.

## Mail

```text
Thunderbird
Evolution
KMail
```

## Calendar

```text
Thunderbird
GNOME Calendar
Apple Calendar
```

При необходимости добавить Outlook.

---

# 82. Phase 76 — Compatibility matrix

Создать:

```text
docs/protocol-matrix.md
```

Формат:

```text
Feature | RFC | Implemented | Tested | Client-tested
```

Пример:

```text
IMAP4rev2 | RFC 9051 | YES | YES | YES
IDLE      | RFC 9051 | YES | YES | YES
QRESYNC   | RFC 7162 | YES | YES | NO
UIDPLUS   | RFC 4315 | YES | YES | YES
```

Нельзя считать feature завершённой только после написания кода.

---

# 83. Phase 77 — Documentation

Создать:

```text
README.md
docs/architecture.md
docs/storage.md
docs/protocol-matrix.md
docs/rfc-baseline.md
docs/development.md
```

README должен включать minimal quick start.

---

# 84. Phase 78 — Deterministic development mode

Добавить:

```toml
[development]
deterministic = true
random_seed = 12345
clock = "2026-01-01T00:00:00Z"
```

Цель:

```text
same input
    ↓
same server state
    ↓
same test output
```

---

# 85. Phase 79 — Test data generator

Команда:

```bash
mailmock seed ./examples/test-data
```

Должна создать:

```text
alice@example.com
bob@example.com
```

и:

```text
INBOX
Sent
Drafts
Trash
Junk
Archive
```

с тестовыми messages и calendars.

---

# 86. Phase 80 — Final MVP acceptance

MVP принимается только после успешного выполнения следующих сценариев.

## Scenario 1 — SMTP delivery

```text
Alice
  |
  | SMTP AUTH
  | MAIL
  | RCPT Bob
  | DATA
  v
Bob INBOX
```

---

## Scenario 2 — IMAP reading

```text
Bob
  |
  | IMAP LOGIN
  | SELECT INBOX
  | SEARCH
  | FETCH
  v
Message
```

---

## Scenario 3 — IMAP real-time

```text
Bob
 |
 | IDLE
 |
 +-------------------+
                     |
Alice SMTP ----------+
                     |
                     v
               * EXISTS
```

---

## Scenario 4 — POP3

```text
Bob POP3
    |
    +-- STAT
    +-- LIST
    +-- RETR
    +-- DELE
    +-- QUIT
```

---

## Scenario 5 — CalDAV

```text
Client
 |
 +-- MKCALENDAR
 +-- PUT event
 +-- GET event
 +-- REPORT
 +-- PUT modified event
 +-- sync-token
```

---

## Scenario 6 — Restart

```text
server
  |
  +-- create messages
  +-- modify flags
  +-- create calendar events
  |
  X restart
  |
  v
state restored
```

---

# 87. Приоритеты

Чтобы coding-agent не пытался сразу реализовать весь RFC universe, использовать следующие приоритеты.

## P0 — обязательный MVP

```text
filesystem storage
users
auth
TLS
SMTP basic + AUTH + STARTTLS
POP3 basic
IMAP core
IMAP IDLE
IMAP UID
CalDAV basic
WebDAV
iCalendar
debug API
tests
```

## P1 — обязательная современная совместимость

```text
SMTPUTF8
PIPELINING
CHUNKING
DSN
IMAP UIDPLUS
IMAP MOVE
CONDSTORE
QRESYNC
CalDAV sync
ETag
scheduling
```

## P2 — дополнительные compatibility features

```text
IMAP COMPRESS
additional AUTH mechanisms
extended WebDAV functionality
advanced iCalendar features
advanced scheduling
```

---

# 88. Критические архитектурные правила

## Rule 1

`core` не должен импортировать `smtp`, `imap`, `pop3`, `caldav`.

---

## Rule 2

`storage` не должен знать о протокольных командах.

---

## Rule 3

Protocol session никогда не изменяет filesystem напрямую.

---

## Rule 4

Все state-changing операции проходят через Core service.

---

## Rule 5

Каждый persistent mutation должен иметь atomic commit semantics.

---

## Rule 6

Event публикуется только после успешного persistent commit.

```text
write
  ↓
commit
  ↓
event
```

никогда:

```text
event
  ↓
write
```

---

## Rule 7

Derived indexes могут быть удалены и перестроены.

---

## Rule 8

`.eml` является immutable после commit.

---

## Rule 9

Протоколы не должны самостоятельно генерировать UID/ETag/ModSeq.

Это делает storage/core.

---

## Rule 10

Capability advertisement должна быть привязана к feature flags.

---

# 89. Recommended internal services

В `core` рекомендуется иметь:

```rust
struct MailDeliveryService;
struct MailboxService;
struct MessageService;
struct CalendarService;
struct SchedulingService;
struct AuthenticationService;
```

Например:

```text
SMTP
 |
 v
MailDeliveryService
 |
 v
MailStore
```

а не:

```text
SMTP
 |
 v
FilesystemMailStore
```

---

# 90. Recommended dependency direction

```text
                 ┌───────────┐
                 │   Core    │
                 └─────┬─────┘
                       │
            ┌──────────┴──────────┐
            │                     │
      ┌─────▼─────┐         ┌────▼────┐
      │  Storage  │         │   Auth  │
      └───────────┘         └─────────┘

      ┌─────────┐ ┌────────┐ ┌────────┐
      │  SMTP   │ │  IMAP  │ │  POP3  │
      └────┬────┘ └────┬───┘ └────┬───┘
           │           │           │
           └───────────┼───────────┘
                       │
                      Core

                 ┌──────────┐
                 │  CalDAV  │
                 └────┬─────┘
                      │
                     Core
```

---

# 91. Suggested implementation order for coding-agent

Coding-agent должен выполнять задачи в следующем порядке:

```text
01 bootstrap
02 configuration
03 logging
04 domain model
05 storage traits
06 filesystem storage
07 atomic persistence
08 locking
09 events
10 users
11 authentication
12 TLS

13 SMTP parser
14 SMTP state machine
15 SMTP delivery
16 SMTP extensions
17 SMTP tests

18 POP3 parser
19 POP3 state machine
20 POP3 storage integration
21 POP3 extensions
22 POP3 tests

23 IMAP lexer
24 IMAP parser
25 IMAP state machine
26 IMAP core commands
27 FETCH
28 STORE
29 SEARCH
30 APPEND
31 UID
32 UIDPLUS
33 MOVE
34 IDLE
35 MODSEQ
36 CONDSTORE
37 QRESYNC
38 IMAP tests

39 HTTP transport
40 WebDAV
41 Calendar storage
42 iCalendar
43 CalDAV collections
44 ETag
45 REPORT
46 sync-token
47 scheduling
48 CalDAV tests

49 debug API
50 session registry
51 transcript
52 seed/reset
53 fault injection

54 testkit
55 cross-protocol tests
56 crash/recovery
57 verifier
58 repair
59 CLI
60 Docker
61 CI
62 interoperability
63 documentation
64 final acceptance
```

---

# 92. Definition of MVP

MVP считается завершённым, если одновременно выполнены все условия:

```text
[✓] Rust-only implementation
[✓] filesystem-only persistent storage
[✓] SMTP
[✓] IMAP
[✓] POP3
[✓] CalDAV
[✓] TLS
[✓] authentication
[✓] local-only delivery
[✓] IMAP IDLE
[✓] IMAP UID
[✓] IMAP synchronization
[✓] POP3 deletion semantics
[✓] SMTP UTF-8
[✓] CalDAV ETag
[✓] CalDAV synchronization
[✓] debug API
[✓] fault injection
[✓] protocol transcript
[✓] recovery after restart
[✓] storage verification
[✓] integration tests
[✓] at least basic real-client interoperability
```

---

# 93. Final implementation principle

Главным объектом разработки является не отдельный SMTP/IMAP/POP3 handler.

Главным объектом является:

```text
                    ┌─────────────────┐
                    │   Domain Model  │
                    └────────┬────────┘
                             │
                    ┌────────▼────────┐
                    │   Core Services │
                    └────────┬────────┘
                             │
                 ┌───────────▼───────────┐
                 │    Storage Traits     │
                 └───────────┬───────────┘
                             │
                    ┌────────▼────────┐
                    │ FilesystemStore │
                    └────────┬────────┘
                             │
                       persistent
                          files
```

Все протоколы должны быть **адаптерами над этой моделью**.

Это позволяет:

* тестировать протокол независимо от storage;
* менять filesystem implementation без переписывания protocol layer;
* добавлять новые протоколы;
* воспроизводить ошибки клиентов;
* полностью восстанавливать состояние после перезапуска;
* использовать MailMock как долговременный integration-test инструмент.

---

# 94. First coding-agent task

Первой задачей агенту следует дать только следующий scope:

```text
Implement Phase 01–03:

1. Create Rust workspace.
2. Create crates:
   core
   storage
   auth
   protocol
   smtp
   imap
   pop3
   webdav
   caldav
   debug-api
   testkit
   mailmock

3. Configure stable Rust.
4. Configure tracing.
5. Implement configuration loading from TOML.
6. Implement configuration validation.
7. Implement initial domain model:
   AccountId
   MailboxId
   MessageId
   MessageUid
   MessageMetadata
   MessageFlags
   CalendarId
   CalendarResourceId

8. Add unit tests.
9. Ensure:
   cargo fmt --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace
   all pass.

Do not implement any protocol functionality yet.
Do not implement filesystem storage yet.
Do not add any database.
```

После успешного завершения этой задачи агенту следует передать **Phase 04–09**, затем SMTP и так далее.

---

Конец `MVP_IMPLEMENTATION_PLAN.md`

