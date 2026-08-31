Да. **Rust здесь является очень подходящим выбором**, и серьёзных причин от него отказываться нет: нужен сетевой сервер с большим количеством одновременно работающих соединений, TLS, потоковой обработкой файлов и строгим контролем состояния — это как раз сильная сторона Rust/Tokio.

Я бы строил сервер не как «почтовый сервер с урезанными возможностями», а как **протокольный mock/emulation server**, у которого единое файловое хранилище является источником истины, а IMAP/POP3/SMTP/CalDAV — лишь разными представлениями над ним.

Для IMAP разумно ориентироваться прежде всего на **IMAP4rev2 (RFC 9051)**, а не на старый IMAP4rev1. Он включает современную модель mailbox/message/UID и, в частности, IDLE; IMAP4rev2 также определяет обязательные `AUTH=PLAIN` и `STARTTLS` на незашифрованном порту. ([RFC Editor][1])

Для SMTP следует поддержать не только базовый SMTP, но ESMTP, submission на 587, SMTP AUTH, STARTTLS, SMTPUTF8, 8BITMIME, SIZE, DSN, CHUNKING/BDAT/BINARYMIME. RFC 6409 определяет message submission, а RFC 3030 — `CHUNKING`/`BDAT` и `BINARYMIME`. 

Для CalDAV это фактически **HTTP/WebDAV + CalDAV + iCalendar**, а не отдельный «текстовый протокол». Нужно закладываться на collection/resource model, ETag, PROPFIND, REPORT, MKCALENDAR и synchronization. Базовый CalDAV определён RFC 4791 поверх WebDAV. ([RFC Editor][2])

## 1. Целевая архитектура

Предлагаю следующую структуру:

```text
                         ┌─────────────────────┐
                         │     Config          │
                         │       TOML          │
                         └──────────┬──────────┘
                                    │
                   ┌────────────────▼────────────────┐
                   │          Application            │
                   │                                 │
                   │  Users / Domains / Auth         │
                   │  Mail Store / Calendar Store    │
                   │  Delivery / Events              │
                   └───────┬────────┬────────┬───────┘
                           │        │        │
                 ┌─────────▼──┐ ┌──▼──────┐ ┌▼───────────┐
                 │ IMAP Server│ │ POP3    │ │ SMTP       │
                 │            │ │ Server  │ │ Server     │
                 └──────┬─────┘ └────┬────┘ └─────┬──────┘
                        │             │            │
                        └─────────────┼────────────┘
                                      │
                           ┌──────────▼───────────┐
                           │     Mail Store       │
                           │ filesystem only      │
                           └──────────┬───────────┘
                                      │
                           ┌──────────▼───────────┐
                           │     CalDAV Store      │
                           │ filesystem only       │
                           └───────────────────────┘
                                     
                           ┌───────────────────────┐
                           │ HTTP/WebDAV/CalDAV     │
                           └───────────────────────┘
```

Ключевой принцип:

> **Протокол не должен ничего знать о формате хранения.**

Например:

```text
IMAP SELECT INBOX
        ↓
MailStore.open_mailbox("user@example.com", "INBOX")
```

или:

```text
SMTP RCPT TO:<bob@example.com>
        ↓
MailStore.append_message("bob@example.com", "INBOX", message)
```

---

# 2. Главный принцип файлового хранения

Не стоит хранить письма просто как:

```text
mail/user/inbox/1.eml
mail/user/inbox/2.eml
mail/user/inbox/3.eml
```

потому что IMAP требует значительно больше состояния.

Предлагаю такой формат:

```text
data/
├── domains/
│   └── example.com/
│       ├── domain.toml
│       ├── users/
│       │   ├── alice/
│       │   │   ├── user.toml
│       │   │   ├── mail/
│       │   │   │   ├── INBOX/
│       │   │   │   │   ├── mailbox.toml
│       │   │   │   │   ├── messages/
│       │   │   │   │   │   ├── 000001.eml
│       │   │   │   │   │   ├── 000002.eml
│       │   │   │   │   │   └── ...
│       │   │   │   │   └── metadata/
│       │   │   │   │       ├── 000001.json
│       │   │   │   │       └── 000002.json
│       │   │   │   ├── Sent/
│       │   │   │   ├── Drafts/
│       │   │   │   └── Trash/
│       │   │   │
│       │   │   └── calendars/
│       │   │       ├── personal/
│       │   │       │   ├── collection.json
│       │   │       │   ├── event-001.ics
│       │   │       │   └── event-002.ics
│       │   │       └── work/
│       │   └── bob/
│       └── ...
└── server.toml
```

### Письмо

`000001.eml`:

```text
Return-Path: <alice@example.com>
From: Alice <alice@example.com>
To: Bob <bob@example.com>
Subject: Test
Date: ...
Message-ID: <...>

Hello
```

`000001.json`:

```json
{
  "uid": 1,
  "uid_validity": 1725100000,
  "modseq": 15,
  "flags": ["\\Seen"],
  "internal_date": "2026-08-31T12:30:00Z",
  "size": 1234,
  "message_id": "<...>"
}
```

**EML является первичным объектом**, metadata — производным состоянием протокольного уровня.

---

# 3. Почему нужны metadata-файлы

IMAP требует:

* UID
* UIDVALIDITY
* FLAGS
* MODSEQ
* internal date
* sequence number
* message size
* mailbox state
* deleted/expunged state
* изменения состояния.

Поэтому нельзя каждый раз вычислять это из имени файла.

Для mailbox:

```toml
uid_validity = 1725100000
next_uid = 10542
highest_modseq = 28491
```

Так мы получаем полноценную IMAP-модель без БД.

Для QRESYNC/CONDSTORE это особенно важно: эти расширения предназначены именно для эффективной синхронизации состояния изменений клиента и сервера. 

---

# 4. Внутренний API сервера

Сначала нужно разработать **не протоколы**, а доменную модель.

Например:

```rust
trait MailStore {
    async fn list_mailboxes(...);
    async fn create_mailbox(...);
    async fn delete_mailbox(...);
    async fn append(...);
    async fn fetch(...);
    async fn store_flags(...);
    async fn search(...);
    async fn copy(...);
    async fn move_message(...);
    async fn expunge(...);
}
```

И:

```rust
trait CalendarStore {
    async fn list_calendars(...);
    async fn create_calendar(...);
    async fn get_resource(...);
    async fn put_resource(...);
    async fn delete_resource(...);
    async fn query(...);
}
```

Протоколы должны обращаться только к этим интерфейсам.

---

# 5. Шаг 1. Каркас Rust-проекта

Создать workspace:

```text
mailmock/
├── Cargo.toml
├── crates/
│   ├── server/
│   ├── core/
│   ├── storage/
│   ├── auth/
│   ├── smtp/
│   ├── imap/
│   ├── pop3/
│   ├── http/
│   ├── caldav/
│   ├── mime/
│   ├── config/
│   └── testkit/
└── tests/
```

Разделение принципиально важно.

Например:

```text
core
  ↓
storage

imap ─────┐
pop3 ─────┤
smtp ─────┤──> core
caldav ───┘
```

а не:

```text
imap → filesystem
smtp → filesystem
pop3 → filesystem
caldav → filesystem
```

---

# 6. Шаг 2. Конфигурация

Основной файл:

```toml
[server]
name = "mailmock"
hostname = "mailmock.local"

[data]
root = "./data"

[network]
bind = "127.0.0.1"

[imap]
port = 143
tls_port = 993

[pop3]
port = 110
tls_port = 995

[smtp]
port = 25
submission_port = 587
tls_port = 465

[caldav]
port = 8080
tls_port = 8443

[tls]
certificate = "./cert/server.crt"
private_key = "./cert/server.key"

[auth]
allow_plain = true
allow_anonymous = false
```

Для mock-сервера полезно добавить:

```toml
[debug]
log_protocol = true
log_auth = false
artificial_delay_ms = 0
```

и особенно:

```toml
[debug.smtp]
accept_external_recipients = false

[debug.mail]
auto_delivery = true
```

---

# 7. Шаг 3. Пользователи

Никакой БД.

```text
users/
    alice/
        user.toml
```

```toml
username = "alice"
domain = "example.com"
password_hash = "..."
enabled = true
```

Не стоит хранить пароль в открытом виде даже у debug-сервера.

При этом можно предусмотреть development-режим:

```toml
password = "alice"
```

но только при явном:

```toml
[development]
allow_plain_passwords = true
```

Для международных username/password надо корректно обращаться с Unicode; RFC 7613 определяет современные правила обработки интернационализированных user/password strings. ([RFC Editor][3])

---

# 8. Шаг 4. Общая authentication subsystem

Нужно сделать единый:

```rust
trait Authenticator {
    async fn authenticate(
        &self,
        mechanism: AuthMechanism,
        data: &[u8]
    ) -> Result<AuthResult>;
}
```

Минимальный набор:

```text
PLAIN
LOGIN
```

и затем:

```text
SCRAM-SHA-256
```

Архитектура должна позволять добавлять:

```text
AUTH mechanism
      ↓
Authenticator
      ↓
Account
```

---

# 9. Шаг 5. TLS

Нужно поддержать два режима:

### Explicit TLS

```text
IMAP 143 + STARTTLS
POP3 110 + STLS
SMTP 25/587 + STARTTLS
```

### Implicit TLS

```text
IMAPS 993
POP3S 995
SMTPS 465
HTTPS CalDAV
```

TLS-слой должен быть общим:

```rust
TlsAcceptor
TlsConnector
```

Для современного сервера основной ориентир — TLS 1.3; при необходимости совместимости стоит дать конфигурационную возможность TLS 1.2. RFC 8446 определяет TLS 1.3, хотя впоследствии он уже был обновлён/заменён более новым RFC, поэтому реализацию лучше привязать к актуальной TLS-библиотеке, а не самостоятельно кодировать правила TLS. ([RFC Editor][4])

---

# 10. Шаг 6. Mailbox storage

Реализовать операции:

```text
create mailbox
delete mailbox
rename mailbox
list mailboxes
append message
get message
delete message
copy message
move message
set flags
get flags
```

Очень важен механизм **atomic commit**.

Например SMTP получил DATA:

```text
incoming/
    tmp-7f83.eml
```

после успешного завершения:

```text
fsync(tmp)
rename(tmp, messages/000123.eml)
write metadata
fsync(metadata)
```

И только после этого сервер отвечает:

```text
250 OK
```

Иначе mock будет периодически создавать очень неприятные трудно воспроизводимые баги.

---

# 11. Шаг 7. Файловые блокировки и concurrency

Нужно определить модель конкурентного доступа.

Например:

```text
Mailbox
   |
   +-- RwLock
   |
   +-- messages
   +-- metadata
   +-- state
```

В памяти:

```rust
MailboxHandle {
    path: PathBuf,
    state: Arc<RwLock<MailboxState>>,
}
```

Файловая система остаётся persistent state, а locks существуют только во время работы процесса.

Нужно отдельно защитить:

* `next_uid`
* `highest_modseq`
* message insertion
* EXPUNGE
* mailbox rename/delete.

---

# 12. Шаг 8. SMTP

Начать с полного базового ESMTP.

Поддержать:

```text
EHLO
HELO
MAIL FROM
RCPT TO
DATA
RSET
NOOP
QUIT
HELP
VRFY
```

RFC 5321 перечисляет именно эти базовые SMTP-команды как минимальный набор SMTP receiver. ([RFC Editor][5])

Затем:

```text
SIZE
8BITMIME
PIPELINING
AUTH
STARTTLS
ENHANCEDSTATUSCODES
SMTPUTF8
DSN
CHUNKING
BINARYMIME
```

SMTPUTF8 нужен для международных адресов/заголовков.

`CHUNKING`:

```text
BDAT <length>
```

вместо:

```text
DATA
```

определён RFC 3030. ([RFC Editor][6])

---

# 13. Шаг 9. SMTP routing

Поскольку сообщения **никогда не уходят с сервера**, routing можно сделать очень простым.

```text
RCPT TO:<bob@example.com>
            ↓
resolve local account
            ↓
MailStore.append(bob, INBOX)
```

Для:

```text
RCPT TO:<unknown@example.com>
```

возвращать обычную SMTP ошибку.

Например:

```text
550 5.1.1 User unknown
```

Никакого DNS:

```text
MX lookup
SMTP relay
queue
retry
```

не требуется.

Это существенно упрощает сервер.

---

# 14. Шаг 10. SMTP submission

Отдельный listener:

```text
587
```

и implicit TLS:

```text
465
```

Submission следует отделить от relay semantics — это именно та архитектура, которую описывает RFC 6409. 

Для mock-сервера:

```text
587 → AUTH required
25  → configurable
465 → TLS + AUTH
```

---

# 15. Шаг 11. IMAP parser

Это одна из самых сложных частей проекта.

Не писать parser в стиле:

```rust
line.split(' ')
```

Нужен полноценный lexer/parser, поскольку есть:

* atoms
* quoted strings
* literals
* literal+
* parenthesized lists
* sequence sets
* NIL
* UTF-8
* binary literals
* BODY[]
* FETCH modifiers.

Лучше сделать отдельный AST:

```rust
enum ImapCommand {
    Capability,
    Login(...),
    Authenticate(...),
    Select(...),
    Fetch(...),
    Store(...),
    Search(...),
    Copy(...),
    Move(...),
    ...
}
```

---

# 16. Шаг 12. IMAP state machine

IMAP должен быть реализован как строгая state machine:

```text
NotAuthenticated
        |
        v
Authenticated
        |
        v
Selected(mailbox)
```

и отдельно:

```text
Logout
```

Команда должна проверяться относительно состояния.

Например:

```text
FETCH
```

до:

```text
SELECT
```

невозможен.

---

# 17. Шаг 13. IMAP4rev2

Сначала реализовать базовый RFC 9051:

```text
CAPABILITY
NOOP
LOGOUT
STARTTLS
AUTHENTICATE
LOGIN
SELECT
EXAMINE
CREATE
DELETE
RENAME
SUBSCRIBE
UNSUBSCRIBE
LIST
NAMESPACE
STATUS
APPEND
CHECK
CLOSE
EXPUNGE
SEARCH
FETCH
STORE
COPY
MOVE
UID
IDLE
```

При этом IMAP4rev2 существенно богаче старого IMAP4rev1 и должен рассматриваться как основной протокол. ([RFC Editor][1])

---

# 18. Шаг 14. IMAP extensions

После базового протокола:

### Обязательно для хорошей совместимости

```text
UIDPLUS
CONDSTORE
QRESYNC
MOVE
IDLE
```

UIDPLUS уменьшает количество операций, необходимых offline-клиентам. ([RFC Editor][7])

CONDSTORE/QRESYNC нужны для нормальной синхронизации нескольких клиентов. 

`MOVE` существенно упрощает работу современных клиентов.

### Далее

```text
LIST-EXTENDED
SPECIAL-USE
STATUS=SIZE
SORT
THREAD
ENABLE
UTF8
COMPRESS
```

COMPRESS определён отдельным IMAP extension RFC 4978. 

---

# 19. Шаг 15. IMAP IDLE

Это отдельная важная задача.

Архитектура:

```text
Mailbox
   |
   +-- EventBus
        |
        +-- IMAP session #1
        +-- IMAP session #2
        +-- IMAP session #3
```

Когда SMTP доставляет новое письмо:

```text
MailStore.append(...)
       ↓
MailboxEvent::MessageAdded
       ↓
EventBus
       ↓
IMAP IDLE sessions
       ↓
* 23 EXISTS
```

Именно это позволит Thunderbird/Outlook/другим клиентам сразу видеть новое сообщение; IDLE предназначен для получения серверных обновлений без постоянного polling. ([RFC Editor][8])

---

# 20. Шаг 16. IMAP SEARCH

Нужно сделать отдельный query engine:

```text
FROM
TO
CC
BCC
SUBJECT
BODY
TEXT
HEADER
SINCE
BEFORE
ON
SENTBEFORE
SENTSINCE
SEEN
UNSEEN
ANSWERED
DELETED
FLAGGED
DRAFT
KEYWORD
LARGER
SMALLER
UID
OR
NOT
```

На первом этапе поиск можно выполнять непосредственно по файловому хранилищу.

Затем добавить **файловый индекс**, например:

```text
indexes/
    subject.idx
    from.idx
    to.idx
    date.idx
```

Это по-прежнему не БД.

---

# 21. Шаг 17. POP3

POP3 существенно проще IMAP.

Поддержать:

```text
USER
PASS
STAT
LIST
RETR
DELE
NOOP
RSET
QUIT
```

и желательно:

```text
CAPA
TOP
UIDL
APOP
STLS
AUTH
```

RFC 1939 определяет базовый POP3 и optional commands вроде TOP. ([RFC Editor][9])

Основная модель POP3:

```text
AUTHORIZATION
       ↓
TRANSACTION
       ↓
UPDATE
```

---

# 22. Шаг 18. POP3 semantics

Очень важный нюанс:

```text
DELE
```

не должен физически удалять письмо немедленно.

Нужно:

```text
marked_for_deletion = true
```

а физическое удаление:

```text
QUIT
```

→ transaction commit.

Это должно быть отражено в файловой модели.

---

# 23. Шаг 19. CalDAV HTTP server

Лучше не писать собственный HTTP parser.

Использовать HTTP stack и реализовать:

```text
GET
PUT
DELETE
OPTIONS
PROPFIND
PROPPATCH
REPORT
MKCOL
MKCALENDAR
```

CalDAV работает поверх WebDAV; поэтому объектная модель HTTP/WebDAV должна быть выделена отдельно. 

---

# 24. Шаг 20. CalDAV filesystem model

Например:

```text
calendars/
    personal/
        collection.toml
        01HF...ics
        01HG...ics
```

`collection.toml`:

```toml
display_name = "Personal"
color = "#4477aa"
timezone = "Europe/Amsterdam"
supported_components = ["VEVENT", "VTODO"]
```

Каждая `.ics` — полноценный iCalendar resource.

---

# 25. Шаг 21. CalDAV ETag

Каждый календарный объект должен иметь стабильный ETag:

```text
event-123.ics
```

→

```text
ETag: "5fa7c01d"
```

При изменении файла ETag меняется.

Для mock-сервера удобно вычислять:

```text
etag = SHA-256(file bytes)
```

или использовать собственный version counter.

---

# 26. Шаг 22. CalDAV REPORT

Нужно реализовать:

```text
calendar-query
calendar-multiget
principal-property-search
```

Иначе большая часть настоящих календарных клиентов не будет работать нормально.

---

# 27. Шаг 23. CalDAV synchronization

Следующий уровень:

```text
sync-token
```

и механизм изменения коллекции.

Здесь можно использовать тот же принцип, что и IMAP MODSEQ:

```text
calendar/
   collection.toml
   change-log/
       000001.json
       000002.json
       000003.json
```

То есть даже synchronization state хранится обычными файлами.

---

# 28. Шаг 24. MIME/RFC 5322 subsystem

Нужен единый MIME subsystem для:

```text
RFC 5322 message
RFC 2045
RFC 2046
RFC 2231
RFC 5322 headers
RFC 6532 UTF-8 headers
```

Он должен уметь:

```text
parse envelope
parse headers
parse multipart
find text/plain
find text/html
find attachments
calculate bodystructure
extract MIME part
```

При этом:

> **Не надо пересобирать исходное письмо при обычном IMAP FETCH.**

Лучше хранить оригинальный `.eml`.

---

# 29. Шаг 25. Message indexing

После базовой работоспособности можно добавить:

```text
metadata/
    000001.json
```

с:

```text
subject
from
to
date
message-id
size
flags
mime structure
```

Тогда `SEARCH SUBJECT` не потребует повторного MIME parse.

---

# 30. Шаг 26. Server Event Bus

Я бы обязательно заложил его сразу.

```rust
enum ServerEvent {
    MessageAdded {
        mailbox: MailboxId,
        uid: u64,
    },

    MessageFlagsChanged {
        mailbox: MailboxId,
        uid: u64,
    },

    MessageExpunged {
        mailbox: MailboxId,
        uid: u64,
    },

    CalendarObjectChanged {
        calendar: CalendarId,
        resource: String,
    },
}
```

Использование:

```text
SMTP
 ↓
MailStore
 ↓
EventBus
 ├── IMAP IDLE
 ├── debug logger
 └── future extensions
```

---

# 31. Шаг 27. Debug API

Поскольку это mock-сервер, я бы добавил ещё **непротокольный debug API**.

Например:

```text
GET /__debug__/users
GET /__debug__/mailboxes
GET /__debug__/messages
GET /__debug__/message/{id}
POST /__debug__/reset
POST /__debug__/seed
```

И особенно:

```text
POST /__debug__/deliver
```

Это позволит тестам делать:

```text
deliver("bob@example.com", message)
```

без SMTP.

Также очень удобно:

```text
GET /__debug__/sessions
```

чтобы видеть:

```text
IMAP  alice@example.com  SELECT INBOX
IMAP  bob@example.com    IDLE
POP3  alice@example.com  TRANSACTION
SMTP  alice@example.com  AUTH
```

---

# 32. Шаг 28. Fault injection

Для отладочного сервера это одна из самых полезных возможностей.

Например:

```toml
[faults]
smtp_data_delay_ms = 0
imap_fetch_delay_ms = 0
drop_connection_probability = 0.0
temporary_error_probability = 0.0
```

Но ещё лучше управлять этим через runtime debug API.

Например:

```text
POST /__debug__/faults
```

Можно имитировать:

```text
421 temporary failure
450 mailbox unavailable
451 local error
452 insufficient storage
```

или:

```text
IMAP BYE
connection reset
delayed EXISTS
```

Это сильно повысит ценность mock-сервера.

---

# 33. Шаг 29. Генерация тестовых данных

Добавить:

```text
seed/
    users.toml
    messages/
    calendars/
```

и команду:

```bash
mailmock seed
```

Например:

```bash
mailmock seed ./test-data
```

После запуска сервер получает:

```text
alice@example.com
bob@example.com
carol@example.com
```

и заранее созданные письма/календари.

---

# 34. Шаг 30. Полностью deterministic mode

Очень полезно для интеграционных тестов:

```toml
[development]
deterministic = true
clock = "2026-01-01T00:00:00Z"
random_seed = 123456
```

Тогда:

* UID
* Message-ID
* даты
* ETag
* server IDs

могут быть повторяемыми.

---

# 35. Шаг 31. Тестовый слой

Нужно писать тесты одновременно с протоколами.

Структура:

```text
tests/
├── smtp/
├── imap/
├── pop3/
├── caldav/
├── auth/
├── storage/
├── concurrency/
└── interoperability/
```

---

# 36. SMTP tests

Например:

```text
EHLO
STARTTLS
AUTH
MAIL FROM
RCPT TO
DATA
```

Проверить:

```text
message appears in INBOX
```

Также:

```text
multiple RCPT
SMTPUTF8
8BITMIME
BDAT
PIPELINING
DSN
invalid commands
oversized message
aborted DATA
connection reset
```

---

# 37. IMAP tests

Отдельно проверять каждую state transition.

Например:

```text
CONNECT
CAPABILITY
STARTTLS
AUTHENTICATE
LIST
SELECT
FETCH
STORE
SEARCH
COPY
MOVE
EXPUNGE
IDLE
LOGOUT
```

И особенно:

```text
SELECT
   ↓
second connection SELECT
   ↓
STORE flags
   ↓
first IDLE receives update
```

---

# 38. POP3 tests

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
```

и обязательную семантику transaction/update.

---

# 39. CalDAV tests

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
If-Match
If-None-Match
sync-token
```

---

# 40. Interoperability tests

После собственных тестов нужно начать прогонять настоящий почтовый клиент.

Например:

```text
Thunderbird
Apple Mail
Outlook
Evolution
KMail
```

Для календарей:

```text
Thunderbird
Apple Calendar
GNOME Calendar
```

Задача здесь не только «ответить на RFC правильно», а обнаружить реальные комбинации команд.

---

# 41. Очень важный момент: protocol compatibility matrix

Нужно создать файл:

```text
docs/protocol-matrix.md
```

Например:

| Feature          | IMAP | POP3 |     SMTP | CalDAV |
| ---------------- | ---: | ---: | -------: | -----: |
| TLS              |    ✓ |    ✓ |        ✓ |      ✓ |
| AUTH             |    ✓ |    ✓ |        ✓ |      ✓ |
| UTF-8            |    ✓ |    — |        ✓ |      ✓ |
| Multiple folders |    ✓ |    — |        — |      ✓ |
| Streaming        |    ✓ |    ✓ |        ✓ |      ✓ |
| Synchronization  |    ✓ |    — |        — |      ✓ |
| Compression      |    ✓ |    — | optional |   HTTP |
| Debug faults     |    ✓ |    ✓ |        ✓ |      ✓ |

И второй уровень:

```text
RFC
command
extension
status
tests
```

Например:

```text
IMAP4rev2
    CAPABILITY   ✓
    SELECT       ✓
    UID          ✓
    IDLE         ✓
    QRESYNC      ✓
    CONDSTORE    ✓
    MOVE         ✓
    UIDPLUS      ✓
```

Это позволит действительно контролировать утверждение «поддерживаются все современные возможности», а не надеяться на субъективную оценку.

---

# 42. Рекомендуемый порядок разработки

Я бы делал **не четыре протокола параллельно**, а в таком порядке.

### Этап 1. Foundation

```text
Rust workspace
Tokio
configuration
logging
TLS
authentication
filesystem abstraction
event bus
```

### Этап 2. Storage

```text
users
mailboxes
messages
metadata
UID
UIDVALIDITY
MODSEQ
atomic writes
locking
```

### Этап 3. SMTP

```text
SMTP
ESMTP
AUTH
STARTTLS
submission
SMTPUTF8
8BITMIME
SIZE
DSN
BDAT
```

После этого уже можно отправить письмо:

```text
alice → bob
```

### Этап 4. POP3

Это будет относительно просто поверх `MailStore`.

### Этап 5. IMAP core

```text
parser
state machine
mailbox operations
FETCH
STORE
SEARCH
UID
```

### Этап 6. IMAP advanced

```text
IDLE
UIDPLUS
MOVE
CONDSTORE
QRESYNC
SPECIAL-USE
LIST extensions
UTF8
COMPRESS
```

### Этап 7. CalDAV/WebDAV

```text
HTTP
WebDAV
collections
iCalendar
CalDAV
REPORT
ETag
sync
```

### Этап 8. Debug subsystem

```text
debug HTTP API
seed
reset
fault injection
session inspector
protocol transcript logging
```

### Этап 9. Interoperability

```text
Thunderbird
Outlook
Apple clients
Linux clients
```

### Этап 10. Packaging

```text
single binary
mailmock.toml
data/
cert/
```

---

# 43. Итоговая структура проекта

Я бы в итоге пришёл примерно к такой структуре:

```text
mailmock/
├── Cargo.toml
├── crates/
│
│   ├── core/
│   │   ├── account
│   │   ├── message
│   │   ├── mailbox
│   │   ├── calendar
│   │   ├── event
│   │   └── error
│   │
│   ├── storage/
│   │   ├── filesystem
│   │   ├── mail_store
│   │   ├── calendar_store
│   │   ├── metadata
│   │   └── locking
│   │
│   ├── auth/
│   │   ├── password
│   │   ├── plain
│   │   ├── login
│   │   └── scram
│   │
│   ├── mail/
│   │   ├── mime
│   │   ├── rfc5322
│   │   └── parser
│   │
│   ├── imap/
│   │   ├── parser
│   │   ├── session
│   │   ├── commands
│   │   ├── responses
│   │   └── extensions
│   │
│   ├── pop3/
│   │   ├── parser
│   │   ├── session
│   │   └── commands
│   │
│   ├── smtp/
│   │   ├── parser
│   │   ├── session
│   │   ├── commands
│   │   └── extensions
│   │
│   ├── http/
│   │   ├── server
│   │   └── webdav
│   │
│   ├── caldav/
│   │   ├── principals
│   │   ├── calendars
│   │   ├── icalendar
│   │   └── reports
│   │
│   ├── debug/
│   │   ├── api
│   │   ├── faults
│   │   ├── seed
│   │   └── inspection
│   │
│   └── server/
│
├── tests/
├── docs/
│   ├── architecture.md
│   ├── storage.md
│   ├── protocol-matrix.md
│   ├── imap.md
│   ├── smtp.md
│   ├── pop3.md
│   └── caldav.md
│
└── examples/
```

## 44. Ключевое архитектурное решение

Я бы зафиксировал следующие правила проекта:

**1. Filesystem — единственный persistent source of truth.**

**2. Никакого SQLite, embedded DB, RocksDB, sled и т. п.**

**3. Metadata/indexes допустимы, если они сами являются обычными файлами и могут быть восстановлены из первичных данных.**

**4. EML-файл неизменяем после commit.**

**5. IMAP/POP3/SMTP/CalDAV не должны напрямую работать с filesystem.**

**6. SMTP delivery и IMAP IDLE общаются через внутренний Event Bus.**

**7. Протокольные parser/state machine отделены от storage.**

**8. Debug API является частью продукта, а не временным инструментом.**

**9. Все расширения протоколов включаются через capability advertisement только после полной реализации.**

**10. Основной режим — localhost/internal-only.** Это mock-сервер, а не production MTA.

И ещё одна важная оговорка: формулировку **«все современные возможности»** я бы в проектной документации формализовал как **«полная реализация выбранного набора актуальных IETF RFC + явно перечисленные extensions в compatibility matrix»**. Иначе это невозможно объективно проверить: SMTP, IMAP и CalDAV имеют большое количество исторических, optional и extension RFC.

Для IMAP базовой точкой следует считать RFC 9051; для SMTP — RFC 5321 + message submission RFC 6409 и актуальные SMTP extensions; для CalDAV — RFC 4791 поверх WebDAV. ([RFC Editor][8])

Следующим шагом логично превратить этот roadmap в **полноценный технический план MVP по итерациям: с конкретными Rust-модулями, структурами `struct/enum/trait`, форматом каждого файла хранилища и последовательностью реализации примерно на 15–25 шагов**.

[1]: https://www.rfc-editor.org/info/rfc9051/?utm_source=chatgpt.com "RFC 9051: Internet Message Access Protocol (IMAP) - Version 4rev2 | RFC Editor"
[2]: https://www.rfc-editor.org/info/rfc4791/?utm_source=chatgpt.com "RFC 4791: Calendaring Extensions to WebDAV (CalDAV) | RFC Editor"
[3]: https://www.rfc-editor.org/info/rfc7613/?utm_source=chatgpt.com "RFC 7613: Preparation, Enforcement, and Comparison of Internationalized Strings Representing Usernames and Passwords | RFC Editor"
[4]: https://www.rfc-editor.org/info/rfc8446/?utm_source=chatgpt.com "RFC 8446: The Transport Layer Security (TLS) Protocol Version 1.3 | RFC Editor"
[5]: https://www.rfc-editor.org/info/rfc5321/?utm_source=chatgpt.com "RFC 5321: Simple Mail Transfer Protocol | RFC Editor"
[6]: https://www.rfc-editor.org/info/rfc3030/?utm_source=chatgpt.com "RFC 3030: SMTP Service Extensions for Transmission of Large and Binary MIME Messages | RFC Editor"
[7]: https://www.rfc-editor.org/info/rfc4315/?utm_source=chatgpt.com "RFC 4315: Internet Message Access Protocol (IMAP) - UIDPLUS extension | RFC Editor"
[8]: https://www.rfc-editor.org/rfc/rfc9051.html?utm_source=chatgpt.com "RFC 9051: Internet Message Access Protocol (IMAP) - Version 4rev2"
[9]: https://www.rfc-editor.org/info/rfc1939/?utm_source=chatgpt.com "RFC 1939: Post Office Protocol - Version 3 | RFC Editor"

