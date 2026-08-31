Да. Ниже — уже не общий roadmap, а **технический план MVP**, который можно практически напрямую передавать агенту/разработчику для реализации.

Я бы зафиксировал архитектуру так: **один Rust workspace, Tokio, filesystem-only storage, единая доменная модель, отдельные protocol adapters, event bus, встроенный debug API**. Базовый IMAP — IMAP4rev2 RFC 9051; UTF-8 уже включён в IMAP4rev2, а отдельный RFC 9755 в 2025 году заменил RFC 6855 именно для IMAP4rev1. ([RFC Editor][1]) Для SMTP базой остаётся RFC 5321 с ESMTP/AUTH/Submission и современными extensions; TLS для access/submission следует строить вокруг TLS 1.2+ с предпочтением implicit TLS.  Для CalDAV — RFC 4791 + WebDAV synchronization RFC 6578 + scheduling RFC 6638 и timezone extension RFC 7809. ([RFC Editor][2])

# 1. Цель MVP

Итоговый executable:

```text
mailmock
```

должен уметь:

```text
                     ┌────────────────────┐
                     │     mailmock        │
                     │                    │
 SMTP 25/587/465 ───►│                    │
 IMAP 143/993 ──────►│                    │
 POP3 110/995 ──────►│  Core + Storage    │
 CalDAV HTTP/HTTPS ─►│                    │
 Debug API ─────────►│                    │
                     └─────────┬──────────┘
                               │
                       filesystem
```

И поддерживать сценарий:

```text
Alice SMTP
   │
   ▼
MailStore
   │
   ▼
Bob / INBOX
   │
   ├──────────► Bob IMAP
   │
   └──────────► Bob POP3
```

и:

```text
Alice CalDAV
      │
      ▼
CalendarStore
      │
      ▼
Bob CalDAV
```

При этом **никакого исходящего SMTP** вообще нет.

---

# 2. Definition of Done

MVP считается готовым, когда выполняется следующее.

### Mail

```text
SMTP → Alice → Bob
SMTP → Alice → Alice
IMAP → read/send/read
POP3 → read/delete
```

### IMAP

Работают:

```text
TLS
AUTH
CAPABILITY
LIST
SELECT
EXAMINE
CREATE
DELETE
RENAME
STATUS
APPEND
FETCH
STORE
SEARCH
COPY
MOVE
EXPUNGE
UID
IDLE
```

и современные synchronization extensions:

```text
UIDPLUS
CONDSTORE
QRESYNC
```

QRESYNC особенно важен: RFC 7162 добавляет эффективную resynchronization с использованием `MODSEQ`, `CHANGEDSINCE`, `VANISHED` и т. д. 

### POP3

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

### SMTP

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
STARTTLS
AUTH
```

и:

```text
SIZE
8BITMIME
PIPELINING
SMTPUTF8
ENHANCEDSTATUSCODES
DSN
CHUNKING
BINARYMIME
```

SMTP AUTH — RFC 4954; DSN — RFC 3461; SMTPUTF8 — соответствующая SMTP extension; CHUNKING/BINARYMIME должны быть реализованы как отдельный DATA path. 

### CalDAV

```text
OPTIONS
GET
PUT
DELETE
PROPFIND
PROPPATCH
REPORT
MKCOL
MKCALENDAR
```

плюс:

```text
ETag
If-Match
If-None-Match
sync-token
calendar-query
calendar-multiget
schedule
freebusy
timezone
```

---

# 3. Технологический стек

Предлагаю:

```text
Rust
Tokio
rustls
serde
toml
tracing
tracing-subscriber
thiserror
uuid
sha2
base64
bytes
http
```

Для HTTP/WebDAV:

```text
hyper
```

или framework поверх Hyper.

Для SMTP/IMAP/POP3 я бы **не брал тяжёлый готовый серверный framework**, потому что здесь нужны собственные state machines.

Для MIME:

```text
mailparse
```

либо собственный минимальный слой поверх parser library.

Для iCalendar:

существующую Rust-библиотеку можно использовать только после проверки её поддержки актуального RFC; доменная модель всё равно должна быть собственной.

Основной принцип:

> Библиотека может разбирать синтаксис, но не должна определять архитектуру сервера.

---

# 4. Workspace

Создать:

```text
mailmock/
├── Cargo.toml
├── Cargo.lock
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
├── config/
├── data/
├── cert/
└── docs/
```

## Ответственность

```text
core
  domain model + traits

storage
  filesystem implementation

auth
  authentication

protocol
  common protocol primitives

smtp
  SMTP state machine

imap
  IMAP parser + state machine

pop3
  POP3 state machine

webdav
  WebDAV/HTTP primitives

caldav
  CalDAV semantics

debug-api
  testing/admin API

testkit
  protocol test clients/helpers

mailmock
  executable
```

---

# 5. Этап 1. Core domain model

Первое, что нужно реализовать.

## Account

```rust
pub struct AccountId {
    pub domain: String,
    pub local: String,
}
```

## Mailbox

```rust
pub struct MailboxId {
    pub account: AccountId,
    pub name: String,
}
```

## Message

```rust
pub struct MessageId(pub String);
```

## UID

```rust
pub struct MessageUid(pub u64);
```

## Calendar

```rust
pub struct CalendarId {
    pub account: AccountId,
    pub name: String,
}
```

## Calendar resource

```rust
pub struct CalendarResourceId {
    pub calendar: CalendarId,
    pub name: String,
}
```

---

# 6. Этап 2. Core traits

### MailStore

```rust
#[async_trait]
pub trait MailStore: Send + Sync {
    async fn list_mailboxes(
        &self,
        account: &AccountId,
    ) -> Result<Vec<MailboxInfo>>;

    async fn create_mailbox(
        &self,
        mailbox: &MailboxId,
    ) -> Result<()>;

    async fn delete_mailbox(
        &self,
        mailbox: &MailboxId,
    ) -> Result<()>;

    async fn rename_mailbox(
        &self,
        mailbox: &MailboxId,
        new_name: &str,
    ) -> Result<()>;

    async fn append(
        &self,
        mailbox: &MailboxId,
        message: NewMessage,
    ) -> Result<StoredMessage>;

    async fn fetch(
        &self,
        mailbox: &MailboxId,
        uid: MessageUid,
    ) -> Result<StoredMessage>;

    async fn update_flags(...);

    async fn search(...);

    async fn copy(...);

    async fn move_message(...);

    async fn expunge(...);
}
```

### CalendarStore

```rust
#[async_trait]
pub trait CalendarStore: Send + Sync {
    async fn list_calendars(...);

    async fn create_calendar(...);

    async fn get_resource(...);

    async fn put_resource(...);

    async fn delete_resource(...);

    async fn query(...);

    async fn changes_since(...);
}
```

---

# 7. Этап 3. Общая модель metadata

Для каждого сообщения:

```text
metadata/<uid>.json
```

Например:

```json
{
  "uid": 42,
  "modseq": 17,
  "flags": ["\\Seen"],
  "internal_date": "2026-08-31T12:00:00Z",
  "size": 18273,
  "message_id": "<abc@example.com>"
}
```

Для mailbox:

```toml
uid_validity = 23872387
next_uid = 43
highest_modseq = 18
```

---

# 8. Этап 4. Правило persistence

Нужно заранее зафиксировать transaction protocol.

### APPEND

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
atomic rename
  ↓
update mailbox state
  ↓
event
```

Нельзя делать:

```text
write directly to final file
```

при наличии одновременно работающих клиентов.

---

# 9. Этап 5. Mailbox locking

В памяти:

```rust
pub struct MailboxRuntime {
    pub state: RwLock<MailboxState>,
    pub events: broadcast::Sender<MailboxEvent>,
}
```

Глобально:

```rust
pub struct RuntimeRegistry {
    mailboxes: DashMap<MailboxId, Arc<MailboxRuntime>>,
}
```

Нельзя создавать несколько независимых runtime-locks для одного mailbox.

---

# 10. Этап 6. Mail events

```rust
pub enum MailEvent {
    MessageAdded {
        mailbox: MailboxId,
        uid: MessageUid,
    },

    MessageFlagsChanged {
        mailbox: MailboxId,
        uid: MessageUid,
        flags: Vec<Flag>,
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

Это будет центральной точкой интеграции.

---

# 11. Этап 7. Authentication

Создать:

```rust
pub trait Authenticator {
    async fn authenticate(
        &self,
        mechanism: AuthMechanism,
        initial_response: Option<&[u8]>,
        stream: &mut dyn AuthStream,
    ) -> Result<AuthIdentity>;
}
```

MVP:

```text
PLAIN
LOGIN
```

Архитектура должна позволять:

```text
SCRAM-SHA-256
EXTERNAL
XOAUTH2
```

позднее.

Важно: PLAIN/LOGIN нельзя рекламировать на незашифрованном канале при конфигурации, запрещающей передачу пароля без TLS; SMTP AUTH RFC 4954 отдельно требует возможности конфигурации, не допускающей plaintext-password mechanisms без защищённого канала. 

---

# 12. Этап 8. TLS subsystem

Создать единый:

```rust
pub struct TlsConfig
```

с:

```text
certificate
private_key
min_version
```

Endpoints:

```text
IMAP 143
IMAPS 993

POP3 110
POP3S 995

SMTP 25
Submission 587
SMTPS 465

HTTP 8080
HTTPS 8443
```

Для email access/submission ориентироваться на TLS 1.2+, приоритетно implicit TLS. 

---

# 13. Этап 9. Configuration

Основной файл:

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
```

---

# 14. Этап 10. User configuration

Например:

```text
data/
└── domains/
    └── example.com/
        └── users/
            └── alice/
                └── user.toml
```

```toml
enabled = true
password_hash = "..."
```

Автоматически создавать стандартные mailbox:

```text
INBOX
Sent
Drafts
Trash
Junk
Archive
```

И специальные IMAP `SPECIAL-USE` attributes.

---

# 15. Этап 11. SMTP parser

Создать:

```rust
enum SmtpCommand {
    Ehlo(String),
    Helo(String),
    Mail(MailFrom),
    Rcpt(RcptTo),
    Data,
    Auth(AuthCommand),
    StartTls,
    Rset,
    Noop,
    Help,
    Quit,
}
```

Parser не должен выполнять команды.

Он только:

```text
bytes → AST
```

---

# 16. Этап 12. SMTP session state machine

```text
Connected
    ↓
Greeted
    ↓
Authenticated?
    ↓
MailTransaction
    ├── MAIL
    ├── RCPT+
    └── DATA/BDAT
    ↓
Commit
```

Состояния:

```rust
enum SmtpState {
    Connected,
    Greeted,
    Authenticated,
    MailTransaction,
    Data,
}
```

---

# 17. Этап 13. SMTP delivery

После:

```text
DATA
```

получить полный RFC 5322 message.

Далее:

```text
for recipient in recipients:
    resolve account
    append(INBOX)
```

Очень важное правило:

> Одно SMTP-сообщение может иметь несколько локальных recipients.

Если:

```text
RCPT TO:<alice@example.com>
RCPT TO:<bob@example.com>
```

объект сообщения физически можно хранить один раз и делать mail-item references.

Для MVP, однако, допускается две физические `.eml` копии — это проще.

---

# 18. Этап 14. SMTP Extensions

Последовательно:

```text
SIZE
8BITMIME
PIPELINING
SMTPUTF8
AUTH
STARTTLS
ENHANCEDSTATUSCODES
DSN
CHUNKING
BINARYMIME
```

DSN должен обрабатывать хотя бы syntactically:

```text
RET
ENVID
NOTIFY
ORCPT
```

и возвращать соответствующие SMTP responses. RFC 3461 определяет DSN extension. 

---

# 19. Этап 15. POP3

Parser:

```rust
enum Pop3Command {
    User(String),
    Pass(String),
    Stat,
    List(Option<u64>),
    Uidl(Option<u64>),
    Retr(u64),
    Top(u64, u64),
    Dele(u64),
    Rset,
    Noop,
    Capa,
    Stls,
    Auth(...),
    Quit,
}
```

State:

```text
Authorization
       ↓
Transaction
       ↓
Update
```

---

# 20. Этап 16. POP3 deletion semantics

В transaction state:

```rust
deleted: HashSet<MessageUid>
```

`DELE`:

```text
metadata не удаляем
```

`QUIT`:

```text
expunge
```

Это соответствует базовой POP3 модели.

---

# 21. Этап 17. IMAP lexer

Это одна из наиболее важных частей всего проекта.

Не делать:

```rust
split_whitespace()
```

Нужен lexer:

```text
Atom
Number
Quoted
Literal
LiteralPlus
ListStart
ListEnd
Asterisk
Nil
Tag
SequenceSet
```

---

# 22. Этап 18. IMAP AST

Например:

```rust
enum ImapCommand {
    Capability,
    Noop,
    Logout,

    StartTls,

    Login {
        username: String,
        password: String,
    },

    Authenticate {
        mechanism: String,
        initial_response: Option<Vec<u8>>,
    },

    List(...),
    Select(...),
    Examine(...),
    Create(...),
    Delete(...),
    Rename(...),
    Status(...),

    Append(...),
    Fetch(...),
    Store(...),
    Search(...),
    Copy(...),
    Move(...),
    Expunge(...),

    Idle,
    Enable(...),

    Uid(Box<ImapCommand>),
}
```

---

# 23. Этап 19. IMAP state machine

Строго:

```rust
enum ImapSessionState {
    NotAuthenticated,
    Authenticated,
    Selected {
        mailbox: MailboxId,
        readonly: bool,
    },
    Logout,
}
```

Команды разрешаются таблицей:

```text
command × state
```

а не набором `if`.

---

# 24. Этап 20. IMAP core

Реализовать в этом порядке:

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

SELECT
EXAMINE
STATUS

FETCH
STORE
SEARCH

APPEND
COPY
EXPUNGE

CREATE
DELETE
RENAME

UID
```

После этого уже можно подключить реальный mail client.

IMAP4rev2 определён RFC 9051 и прямо включает операции над mailbox, flags, search, fetch и synchronization model. ([RFC Editor][1])

---

# 25. Этап 21. IMAP flags

Сделать:

```rust
enum SystemFlag {
    Seen,
    Answered,
    Flagged,
    Deleted,
    Draft,
}
```

и:

```rust
Keyword(String)
```

Должны корректно работать:

```text
\Seen
\Answered
\Flagged
\Deleted
\Draft
\Recent
```

с оговорками, соответствующими IMAP4rev2.

---

# 26. Этап 22. IMAP FETCH

Сначала:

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
```

Затем:

```text
BODY.PEEK[]
BODY[]
BODY[HEADER]
BODY[TEXT]
BODY[MIME]
```

и partial fetch:

```text
BODY[]<offset.count>
```

---

# 27. Этап 23. IMAP SEARCH

Parser:

```rust
enum SearchKey {
    All,
    Answered,
    Deleted,
    Draft,
    Flagged,
    Seen,
    Unseen,

    From(String),
    To(String),
    Cc(String),
    Bcc(String),
    Subject(String),
    Body(String),
    Text(String),

    Before(Date),
    Since(Date),
    On(Date),

    Larger(u64),
    Smaller(u64),

    Uid(SequenceSet),

    Not(Box<SearchKey>),
    Or(Box<SearchKey>, Box<SearchKey>),
    And(Vec<SearchKey>),
}
```

На MVP — linear scan.

---

# 28. Этап 24. IMAP UIDPLUS

Хранить:

```text
UIDVALIDITY
UID
UIDNEXT
```

и реализовать responses:

```text
APPENDUID
COPYUID
```

---

# 29. Этап 25. IMAP MOVE

Важно реализовать:

```text
MOVE
UID MOVE
```

как атомарную с точки зрения протокола операцию:

```text
copy
 + expunge source
```

но клиент должен увидеть правильные UID/EXPUNGE semantics.

---

# 30. Этап 26. IMAP CONDSTORE/QRESYNC

Добавить:

```text
modseq
highest_modseq
```

к каждому message.

Каждое изменение flags:

```text
highest_modseq++
message.modseq = highest_modseq
```

Хранить журнал:

```text
changes/
    000001.json
    000002.json
    ...
```

Например:

```json
{
  "modseq": 82,
  "uid": 41,
  "operation": "flags",
  "flags": ["\\Seen"]
}
```

Для EXPUNGE:

```json
{
  "modseq": 83,
  "uid": 41,
  "operation": "expunge"
}
```

Это непосредственно соответствует модели CONDSTORE/QRESYNC, где MODSEQ отслеживает изменения состояния сообщений, а QRESYNC позволяет восстанавливать состояние и expunged UIDs эффективнее. 

---

# 31. Этап 27. IMAP IDLE

Использовать:

```rust
broadcast::channel::<MailboxEvent>()
```

При:

```text
IDLE
```

session подписывается:

```rust
let mut events = mailbox.events.subscribe();
```

И:

```text
MessageAdded
      ↓
* n EXISTS
```

или:

```text
MessageFlagsChanged
      ↓
* n FETCH (...)
```

Это один из важнейших interoperability features.

---

# 32. Этап 28. UTF-8

IMAP4rev2 уже включает UTF-8 capability; RFC 9755 отдельно уточняет UTF-8 для IMAP4rev1 и прямо отмечает, что для IMAP4rev2 отдельное расширение не требуется. ([RFC Editor][3])

Поэтому внутренне:

```rust
String
```

используется везде, где протокол допускает Unicode.

Запрещено использовать:

```rust
ASCII-only String assumptions
```

для:

```text
mailbox names
addresses
subjects
headers
calendar names
```

---

# 33. Этап 29. CalDAV HTTP core

HTTP server:

```text
HTTP connection
      ↓
request parser
      ↓
auth
      ↓
route
      ↓
WebDAV handler
      ↓
CalDAV handler
```

Routes:

```text
/.well-known/caldav
/caldav/{user}/
```

Допускается конфигурируемая base URL.

---

# 34. Этап 30. WebDAV layer

Сначала:

```text
OPTIONS
PROPFIND
GET
PUT
DELETE
MKCOL
```

Потом:

```text
PROPPATCH
REPORT
```

WebDAV является фундаментом CalDAV, поэтому не надо помещать WebDAV логику непосредственно в CalDAV handlers. RFC 4791 определяет CalDAV именно как расширение WebDAV. ([RFC Editor][2])

---

# 35. Этап 31. Calendar storage

Структура:

```text
calendars/
└── alice/
    └── personal/
        ├── collection.toml
        ├── event-001.ics
        ├── event-002.ics
        └── changes/
            ├── 000001.json
            └── 000002.json
```

---

# 36. Этап 32. iCalendar

Минимально полноценная модель должна понимать:

```text
VCALENDAR
VEVENT
VTODO
VJOURNAL
VTIMEZONE
```

и properties:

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
ATTENDEE
ORGANIZER
RECURRENCE-ID
SEQUENCE
```

---

# 37. Этап 33. CalDAV REPORT

Реализовать:

```text
calendar-query
calendar-multiget
```

и:

```text
DAV:sync-collection
```

Последнее критично для полноценной синхронизации: RFC 6578 определяет sync token и возврат только изменённых/удалённых ресурсов после предыдущего состояния. 

---

# 38. Этап 34. CalDAV ETag

Для каждого `.ics`:

```text
etag = SHA256(content)
```

В HTTP:

```text
ETag: "..."
```

Поддержать:

```text
If-Match
If-None-Match
```

---

# 39. Этап 35. Calendar sync log

Например:

```json
{
  "token": 17,
  "resource": "event-001.ics",
  "operation": "modified",
  "etag": "..."
}
```

При удалении:

```json
{
  "token": 18,
  "resource": "event-001.ics",
  "operation": "deleted"
}
```

---

# 40. Этап 36. CalDAV scheduling

Следующий слой:

```text
calendar-auto-schedule
```

Создание/изменение/удаление event:

```text
VEVENT
   │
   ├── ORGANIZER
   └── ATTENDEE
```

должно приводить к внутреннему scheduling event.

RFC 6638 определяет именно scheduling operations и implicit scheduling; он также описывает scheduling между пользователями одной системы, что идеально совпадает с нашим mock-сценарием. ([RFC Editor][4])

---

# 41. Этап 37. Связать CalDAV и Mail

Если:

```text
alice@example.com
ORGANIZER
```

создаёт:

```text
bob@example.com
ATTENDEE
```

сервер может:

```text
update bob calendar
```

и дополнительно создать scheduling email.

То есть:

```text
CalDAV
  ↓
CalendarStore
  ↓
SchedulingEngine
  ├── CalendarStore
  └── MailStore
```

Это очень полезно для тестирования реальных clients.

---

# 42. Этап 38. Debug API

Добавить отдельный HTTP endpoint:

```text
/__debug__/
```

### Состояние сервера

```http
GET /__debug__/status
```

### Users

```http
GET /__debug__/users
```

### Mailboxes

```http
GET /__debug__/mailboxes/{user}
```

### Messages

```http
GET /__debug__/messages/{user}/{mailbox}
```

### Message

```http
GET /__debug__/message/{id}
```

### Sessions

```http
GET /__debug__/sessions
```

---

# 43. Этап 39. Debug delivery API

Очень полезная команда:

```http
POST /__debug__/deliver
```

JSON:

```json
{
  "from": "test@example.com",
  "to": ["alice@example.com"],
  "subject": "Test message",
  "body": "Hello"
}
```

Это позволяет тесту мгновенно создать письмо:

```text
debug API
    ↓
MailStore
    ↓
IMAP IDLE
```

без прохождения SMTP.

---

# 44. Этап 40. Seed API

Добавить:

```http
POST /__debug__/reset
POST /__debug__/seed
```

Пример:

```json
{
  "users": [
    {
      "username": "alice",
      "password": "alice"
    },
    {
      "username": "bob",
      "password": "bob"
    }
  ]
}
```

---

# 45. Этап 41. Fault injection

Конфигурация:

```toml
[faults]
smtp_delay_ms = 0
imap_delay_ms = 0
pop3_delay_ms = 0
caldav_delay_ms = 0

connection_drop_probability = 0.0
temporary_error_probability = 0.0
```

И runtime API:

```http
PUT /__debug__/faults
```

Например:

```json
{
  "smtp": {
    "temporary_failure": true
  }
}
```

---

# 46. Этап 42. Protocol transcript

Для отладки клиентов это чрезвычайно полезно.

Лог:

```text
session=42
protocol=imap
direction=C
line="A001 SELECT INBOX"

session=42
protocol=imap
direction=S
line="* 12 EXISTS"
```

В конфигурации:

```toml
[debug]
protocol_transcript = true
```

Пароли при этом обязательно маскировать:

```text
AUTH PLAIN ********
```

---

# 47. Этап 43. Session registry

В памяти:

```rust
struct SessionInfo {
    id: Uuid,
    protocol: Protocol,
    remote_addr: SocketAddr,
    user: Option<AccountId>,
    state: SessionState,
    connected_at: DateTime<Utc>,
}
```

Registry:

```rust
DashMap<Uuid, SessionInfo>
```

Это даст возможность через debug API видеть:

```text
IMAP alice SELECT INBOX
IMAP alice IDLE
SMTP bob AUTH
POP3 bob TRANSACTION
```

---

# 48. Этап 44. Integration test harness

`testkit` должен уметь:

```rust
ImapClient
Pop3Client
SmtpClient
CalDavClient
```

Чтобы тест выглядел примерно так:

```rust
let server = TestServer::start().await;

server.create_user("alice", "secret").await;
server.create_user("bob", "secret").await;

let mut smtp = SmtpClient::connect(...).await?;

smtp.login("alice", "secret").await?;
smtp.send(...).await?;

let mut imap = ImapClient::connect(...).await?;
imap.login("bob", "secret").await?;
imap.select("INBOX").await?;

let messages = imap.search("ALL").await?;

assert_eq!(messages.len(), 1);
```

---

# 49. Этап 45. Главные integration scenarios

Обязательно реализовать тесты:

### SMTP → IMAP

```text
Alice SMTP
   ↓
Bob INBOX
   ↓
Bob IMAP FETCH
```

### SMTP → POP3

```text
Alice SMTP
   ↓
Bob INBOX
   ↓
Bob POP3 RETR
```

### IMAP flags

```text
IMAP STORE \Seen
   ↓
storage
   ↓
second IMAP FETCH FLAGS
```

### IMAP IDLE

```text
Bob IDLE
Alice SMTP → Bob
Bob receives EXISTS
```

### IMAP QRESYNC

```text
client SELECT
disconnect
STORE flags externally
reconnect QRESYNC
```

### CalDAV

```text
PUT event
 ↓
GET event
 ↓
REPORT
 ↓
change
 ↓
sync-token
```

### Scheduling

```text
Alice creates event
   ↓
Bob attendee
   ↓
Bob calendar updated
   ↓
optional mail notification
```

---

# 50. Этап 46. Crash/recovery tests

Это особенно важно при filesystem-only architecture.

Тесты:

```text
append interruption
metadata interruption
rename interruption
process crash
restart
```

После restart:

```text
mailbox state
UID
UIDVALIDITY
MODSEQ
messages
flags
calendar resources
sync-token
```

должны остаться консистентными.

---

# 51. Этап 47. Storage verifier

Сделать CLI:

```bash
mailmock verify
```

Он проверяет:

```text
UID uniqueness
metadata ↔ eml correspondence
UIDVALIDITY
MODSEQ
orphan metadata
orphan message
invalid calendar files
broken sync logs
```

Очень рекомендую сделать это **до завершения MVP**, потому что отсутствие БД переносит ответственность за consistency на storage layer.

---

# 52. Этап 48. Recovery

CLI:

```bash
mailmock repair
```

Например:

```text
rebuild metadata
rebuild indexes
recalculate sizes
repair mailbox state
rebuild calendar sync state
```

Все производные данные должны быть восстанавливаемыми.

---

# 53. Этап 49. CLI

Итоговый интерфейс:

```bash
mailmock start
mailmock stop
mailmock verify
mailmock repair
mailmock seed
mailmock user add
mailmock user remove
mailmock mailbox list
mailmock version
```

Основной запуск:

```bash
mailmock start --config mailmock.toml
```

---

# 54. Этап 50. Docker

Сделать:

```text
Dockerfile
docker-compose.yml
```

Но filesystem storage должен монтироваться:

```text
./data:/data
```

Сервер не должен зависеть от Docker.

---

# 55. Итоговая структура filesystem

Я бы зафиксировал её именно такой:

```text
data/
├── server.toml
│
├── domains/
│   └── example.com/
│       ├── domain.toml
│       │
│       └── users/
│           ├── alice/
│           │   ├── user.toml
│           │   │
│           │   ├── mail/
│           │   │   ├── INBOX/
│           │   │   │   ├── mailbox.toml
│           │   │   │   ├── messages/
│           │   │   │   │   ├── 00000001.eml
│           │   │   │   │   └── 00000002.eml
│           │   │   │   ├── metadata/
│           │   │   │   │   ├── 00000001.json
│           │   │   │   │   └── 00000002.json
│           │   │   │   └── changes/
│           │   │   └── ...
│           │   │
│           │   └── calendars/
│           │       ├── personal/
│           │       │   ├── collection.toml
│           │       │   ├── event1.ics
│           │       │   └── changes/
│           │       └── ...
│           │
│           └── bob/
│
└── indexes/
```

---

# 56. Что хранить в памяти

Только runtime state:

```text
connections
sessions
locks
event channels
open mailbox state
cached metadata
```

Никогда не считать memory state источником истины.

После:

```bash
kill -9
```

сервер должен восстановиться из `data/`.

---

# 57. Что категорически не делать

### Не делать отдельное хранилище под каждый протокол

Плохо:

```text
smtp/
imap/
pop3/
caldav/
```

Каждый со своей моделью.

Нужно:

```text
core
  ↓
store
```

### Не превращать `.json` в мини-БД

Не делать один гигантский:

```text
messages.json
```

на весь сервер.

Один объект → один файл значительно лучше для mock-сервера.

### Не делать filesystem scan на каждый запрос

После открытия mailbox загружать metadata:

```text
disk
 ↓
MailboxRuntime
```

а изменения синхронно писать обратно.

---

# 58. Порядок реальной разработки

Я бы дал агенту именно такую последовательность:

```text
01  workspace
02  config
03  error/logging
04  domain model
05  MailStore traits
06  CalendarStore traits
07  filesystem storage
08  atomic persistence
09  mailbox locking
10  users/auth
11  TLS
12  SMTP parser
13  SMTP state machine
14  SMTP delivery
15  SMTP extensions
16  POP3 parser
17  POP3 state machine
18  POP3 extensions
19  IMAP lexer
20  IMAP parser
21  IMAP state machine
22  IMAP mailbox commands
23  IMAP FETCH
24  IMAP SEARCH
25  IMAP UID
26  IMAP UIDPLUS
27  IMAP MOVE
28  IMAP IDLE
29  IMAP CONDSTORE
30  IMAP QRESYNC
31  HTTP server
32  WebDAV
33  CalDAV collections
34  iCalendar parser
35  CalDAV REPORT
36  ETag
37  sync-token
38  CalDAV scheduling
39  debug API
40  session inspector
41  seed/reset
42  fault injection
43  transcript logging
44  testkit
45  integration tests
46  crash/recovery tests
47  verify
48  repair
49  CLI
50  Docker/package
```

---

# 59. Разбиение на MVP iterations

Чтобы агенту было удобнее работать, эти 50 шагов я бы объединил в **10 законченных итераций**.

| Iteration | Результат                                     |
| --------- | --------------------------------------------- |
| I1        | Rust skeleton + config + logging + TLS        |
| I2        | filesystem storage + users + mailboxes        |
| I3        | SMTP → filesystem delivery                    |
| I4        | POP3                                          |
| I5        | IMAP basic                                    |
| I6        | IMAP advanced/sync                            |
| I7        | WebDAV + CalDAV basic                         |
| I8        | CalDAV sync + scheduling                      |
| I9        | Debug API + fault injection                   |
| I10       | interoperability + crash/recovery + packaging |

После **I3** уже существует рабочий сервер, который принимает SMTP и сохраняет письма.

После **I4** его можно использовать с простейшими POP3 clients.

После **I6** получается уже полноценный mail mock.

После **I8** — полноценный mail/calendar mock.

---

# 60. Критическая архитектурная граница

В коде я бы специально добивался вот такой зависимости:

```text
                   ┌─────────────┐
                   │    Core     │
                   └──────┬──────┘
                          │
                   ┌──────▼──────┐
                   │   Storage   │
                   └─────────────┘
                          ▲
            ┌─────────────┼─────────────┐
            │             │             │
        ┌───┴───┐     ┌───┴───┐     ┌───┴───┐
        │ SMTP  │     │ IMAP  │     │ POP3  │
        └───────┘     └───────┘     └───────┘
                          │
                     ┌────┴────┐
                     │ CalDAV  │
                     └─────────┘
```

И **никогда**:

```text
SMTP → IMAP
IMAP → SMTP
POP3 → IMAP
CalDAV → SMTP
```

Исключение — только через Core/EventBus:

```text
CalDAV
  ↓
SchedulingEvent
  ↓
Core
  ├── CalendarStore
  └── MailStore
```

---

# 61. Главный принцип реализации

Самая важная часть всего проекта — не SMTP и не IMAP.

Это:

```text
                    DOMAIN MODEL
                         │
                         ▼
                  ┌─────────────┐
                  │ MailStore   │
                  │ CalendarStore│
                  └──────┬──────┘
                         │
                  FILESYSTEM ONLY
                         │
             ┌───────────┴───────────┐
             │                       │
          metadata                  data
             │                       │
             └──────────┬────────────┘
                        │
                   recoverable
```

То есть storage должен быть спроектирован таким образом, чтобы:

> **протоколы можно было сколько угодно переписывать, а формат хранения и доменная модель оставались стабильными.**

Именно это сделает проект пригодным не просто как демонстрацию RFC, а как долговременный **mock/integration-test сервер для разработки почтовых и календарных клиентов**.

### Нормативный baseline MVP

Я бы зафиксировал в `docs/rfc-baseline.md` следующие основные документы:

```text
IMAP:
  RFC 9051       IMAP4rev2
  RFC 7162       CONDSTORE/QRESYNC
  RFC 4315       UIDPLUS
  RFC 5161       ENABLE
  RFC 4978       COMPRESS
  RFC 9755       UTF-8 (для IMAP4rev1 compatibility)

SMTP:
  RFC 5321       SMTP
  RFC 6409       Message Submission
  RFC 4954       SMTP AUTH
  RFC 3461       DSN
  SMTPUTF8       RFC 6531
  CHUNKING       RFC 3030
  TLS            RFC 8314

POP3:
  RFC 1939       POP3
  RFC 5034       POP3 AUTH
  RFC 2595/related TLS semantics

CalDAV:
  RFC 4791       CalDAV
  RFC 4918       WebDAV
  RFC 5545       iCalendar
  RFC 6578       WebDAV Sync
  RFC 6638       CalDAV Scheduling
  RFC 7809       Time Zones
  RFC 6764       Service Discovery
```

Особенно важно, что RFC 9755, опубликованный в марте 2025 года, уже заменил RFC 6855, но прямо говорит, что его расширение не распространяется на IMAP4rev2, поскольку нужная UTF-8 функциональность уже входит в RFC 9051. ([RFC Editor][3])


