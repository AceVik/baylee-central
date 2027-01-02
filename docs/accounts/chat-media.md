# Private chat files

[Accounts](README.md) · [Message delivery](central-chat.md) · [Operations](../operations.md#private-chat-files)

The [Rust contract](../../crates/central-api/src/chat_media.rs) defines two
binary routes and the new native operation `chat_media`. Only the installed
client uses them. Without the service setting they return `Rejected`.
A client that receives that answer must keep the original private. An
earlier server may also lack the route altogether.

## Sending

Make a fresh random encryption key and a separate random 32-byte access
secret per file. Seal and pad on the device. Keep the key, secret, original
length and plaintext digest inside the existing encrypted message. Keep
that message within 4,096 plaintext bytes and include words older clients
can show. The service does not parse the attachment or update a message
when a file expires. It sees the kind and ciphertext length.

Both routes require the usual signed native session, current terms and
`Baylee-Central-Protocol: 3`. Use a direct TLS connection to Central,
without redirects, cookies, query parameters, compression or chunked
request framing. Only the session goes in Authorization. Send exactly
one Content-Length. Integers in binary frames are big-endian.

### PUT /v1/chat-media/upload

Use `application/octet-stream`. Follow the 69-byte prefix immediately with
the ciphertext, including any nonce and authentication overhead.

| Offset | Bytes | Value |
| --- | ---: | --- |
| 0 | 1 | Picture 1, voice 2 or video 3 |
| 1 | 4 | Exact ciphertext length, at least 1,024 |
| 5 | 32 | SHA-256 of ciphertext |
| 37 | 32 | SHA-256 of access secret |
| 69 | declared length | Ciphertext |

The default maximum sealed lengths are 8 MiB for pictures, 2 MiB for
voice and 64 MiB for video. Leave room for padding and overhead. The sender must
have an accepted contact or belong to a personal group. No recipient is
named. A successful response is HTTP 200 with JSON `Stored`. Expiry is
Unix time in seconds. Publish the message only after this response.
If the response is lost, check the owner's list for abandoned uploads.
The service does not deduplicate files.

Pad to at least 1 KiB of sealed bytes. The account can hold up to 4,096
live files and pending uploads together. The defaults allow 60 starts
per rolling hour, two concurrent uploads per account and 16 in total.
Valid starts count even when capacity is unavailable or a transfer
stops early. Default storage is 512 MiB per account and 20 GiB in all.
The default lifetime is 30 days.

For both kinds of PUT, send the complete prefix within five seconds.
Then send at least 16 KiB per five seconds until the body is complete.
The overall deadline defaults to 60 seconds, one more for every whole
128 KiB and at most 240.

For a framing example, use 1,024 zero bytes as synthetic ciphertext
and the 32 successive bytes 00 through 1f as a test secret. The prefix
below is in hex with line breaks for reading. Append exactly 1,024 zero
bytes after it. Use fresh secrets and real sealed bytes for a delivery.

```http
PUT /v1/chat-media/upload HTTP/1.1
Host: <Central>
Baylee-Central-Protocol: 3
Authorization: Bearer <native session>
Content-Type: application/octet-stream
Content-Length: 1093

03 00000400
5f70bf18a086007016e948b04aed3b82103a36bea41755b6cddfaf10ace3c6ef
630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd
```

One possible answer is

```json
{"id":[1,162,206,139,212,0,112,0,128,0,0,0,0,0,0,1],"expires":1801353600}
```

### POST /v1/chat-media/download

The same example gives this 48-byte body. The first 16 bytes are the
returned UUID in network order. The remaining bytes are the secret itself.

```http
POST /v1/chat-media/download HTTP/1.1
Host: <Central>
Baylee-Central-Protocol: 3
Authorization: Bearer <native session>
Content-Type: application/octet-stream
Content-Length: 48

01a2ce8bd40070008000000000000001
000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f
```

HTTP 200 streams `application/octet-stream`, here the 1,024 zero bytes with
Content-Length 1024. Authenticate every segment, the final marker,
length and plaintext digest before decoding or displaying anything.
An unknown, expired, withdrawn, missing or inaccessible file and a wrong
secret give the same HTTP 404. Treat that as unavailable. Never put the
file ID or secret in a URL, header, diagnostic or log.

Whatever the file, the listener answers 403 for a refused request or
session, 429 when busy and 503 for temporary service failure.
For 429 or 503, wait before retrying. Each account can have two downloads
in progress, and the native listener allows 24 in all. A one-hour window
starts at the first lookup. It allows 2,048 starts and 2 GiB per account.
Each lookup reserves 64 MiB until the length is known. A failed lookup
costs a start only. Once the stream starts, its full size counts even
if the reader disconnects. The connection closes after 45 seconds
without a successful write or ten minutes of streaming.

A signed-in owner also needs the secret. Other readers must be accepted
contacts of the owner or share an accepted group membership with the
owner, without a block in either direction. A change of relationship can
end access to earlier deliveries. See the [threat model](../security/threat-model.md#private-chat-files).

## Native requests

Use the existing JSON route `POST /v1/native`. The new request and
response leave all previous shapes unchanged. For example, the first
owner page is requested with

```json
{"operation":"chat_media","request":{"action":"list","after":null}}
```

The response has `"result":"chat_media"` and an `answer` object. IDs in JSON are
arrays of 16 bytes. The inner `answer` tag names the result.

| Action | Fields | Result |
| --- | --- | --- |
| `list` | `after` is null or the preceding page's last ID | `list` with `files` (up to 100, ascending ID, each with `stored`, `kind` and `bytes`), `more` and `room` in bytes |
| `delete` | `id` | `deleted` after withdrawing the owner's file for everyone |
| `report` | `seq`, `id`, `secret`, `note`, `evidence` | `reported` with `report`, the report ID |

For the example above, a first page could look like this.

```json
{
  "result": "chat_media",
  "answer": {
    "answer": "list",
    "files": [
      {
        "stored": {"id": [1,162,206,139,212,0,112,0,128,0,0,0,0,0,0,1], "expires": 1801353600},
        "kind": "video",
        "bytes": 1024
      }
    ],
    "more": false,
    "room": 536869888
  }
}
```

A sender can still manage files after leaving a group or losing a
contact. Room accounts for pending uploads, the store and the disk floor.
It is a snapshot. Reclaimed space may take a second to appear.
A full store or exhausted budget returns `Busy` (429).
A body deadline returns 408. Restart a failed upload from the beginning.

## Reporting a delivery

An account may report each file once, up to five filings in a rolling
hour and 20 in 24 hours. An account can spend up to 256 MiB in
[report charges](../operations/reports.md#private-chat-reports) over
the maximum retention period. Only one evidence upload per account
and four in all can be in progress at once.

Use the inbox delivery's `seq`, the file ID and the 32 secret bytes in
the request body, plus a nonblank note of up to 4,000 characters.
Set `evidence` to null unless the reporter explicitly agrees to share an
opened copy with administrators. No message key or file key is requested.

With consent, send `evidence` as an object with `bytes` and `sha256`
(an array of 32 bytes) for that opened copy. Within an hour use the same
native session and the same PUT route with Content-Type
`application/vnd.baylee.report-evidence`. Prefix the opened bytes with
the 16 raw bytes of the returned **report** ID. Content-Length includes
the prefix. The report's client attachment limit is 4 MiB. A part can be
stored once, with success 204. A failed part leaves the report in place.
Pictures must be PNG, JPEG or WebP and stand still. For a video send one
such picture, a sheet of its stills: nobody at the desk opens the video
itself. The [desk](../operations/reports.md#private-chat-reports) shows
the bounded rendition only on request. A recording is a download.
