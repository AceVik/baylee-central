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
| 1 | 4 | Exact ciphertext length, positive |
| 5 | 32 | SHA-256 of ciphertext |
| 37 | 32 | SHA-256 of access secret |
| 69 | declared length | Ciphertext |

The default maximum sealed lengths are 2 MiB for pictures and voice and
16 MiB for video. Leave room for padding and overhead. The sender must
have an accepted contact or belong to a personal group. No recipient is
named. A successful response is HTTP 200 with JSON `Stored`. Expiry is
Unix time in seconds. Publish the message only after this response.
If the response is lost, check the owner's list for abandoned uploads.
The service does not deduplicate files.

For a framing example only, take the three test bytes `61 62 63` as
ciphertext and the 32 successive bytes 00 through 1f as the secret. Never
use these values as keys or secrets. Send the following 72 bytes, shown
in hex with line breaks for reading. The HTTP header placeholders below
stand for the normal native session and host.

```http
PUT /v1/chat-media/upload HTTP/1.1
Host: <Central>
Baylee-Central-Protocol: 3
Authorization: Bearer <native session>
Content-Type: application/octet-stream
Content-Length: 72

03 00000003
ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
630dcd2966c4336691125448bbb25b4ff412a49c732db2c8abc1b8581bd710dd
616263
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

HTTP 200 streams `application/octet-stream`, Content-Length 3 here, bytes
`61 62 63`. The client must authenticate every segment, the final marker,
length and plaintext digest before decoding or displaying anything.
An unknown, expired, withdrawn, missing or inaccessible file and a wrong
secret give the same HTTP 404. Treat that as unavailable. Never put the
file ID or secret in a URL, header, diagnostic or log.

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
        "bytes": 3
      }
    ],
    "more": false,
    "room": 209715197
  }
}
```

A sender can still manage files after leaving a group or losing a
contact. Room accounts for pending uploads, the store and the disk floor.
It is a snapshot. A full store or exhausted budget returns `Busy` (429).
A body deadline returns 408. Restart a failed upload from the beginning.

## Reporting a delivery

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
Pictures must be PNG, JPEG or WebP. The [desk](../operations/reports.md#private-chat-reports)
shows the bounded rendition only on request. Voice and video are downloads.
