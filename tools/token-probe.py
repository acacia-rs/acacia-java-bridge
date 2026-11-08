"""Fake loopback Java server for the login-token check: usage token-probe.py <port-file> <result-file>.

Accepts one login, sends the bridge's `acacia_bridge:auth` query (data "12345"), writes `answered <bytes>` or
`unanswered` to <result-file>, then disconnects the client. Writes its port to <port-file> once listening.
"""

import socket
import sys

CHANNEL = b"acacia_bridge:auth"


def varint(n: int) -> bytes:
    out = bytearray()
    while True:
        out.append(n & 0x7F | (0x80 if n > 0x7F else 0))
        n >>= 7
        if not n:
            return bytes(out)


def read_varint(f) -> int:
    n = shift = 0
    while True:
        b = f.read(1)[0]
        n |= (b & 0x7F) << shift
        if not b & 0x80:
            return n
        shift += 7


def packet(f) -> bytes:
    return f.read(read_varint(f))


def send(conn, body: bytes) -> None:
    conn.sendall(varint(len(body)) + body)


def main() -> None:
    server = socket.socket()
    server.bind(("127.0.0.1", 0))
    server.listen(4)
    open(sys.argv[1], "w").write(str(server.getsockname()[1]))
    result = "no login"
    while result == "no login":
        conn, _ = server.accept()
        f = conn.makefile("rb")
        try:
            intent = packet(f)
            if not intent.endswith(b"\x02"):  # status pings and transfers: ignore
                continue
            packet(f)  # Login Start
            send(conn, varint(4) + varint(7) + varint(len(CHANNEL)) + CHANNEL + b"12345")
            reply = packet(f)  # Login Plugin Response: id 2, message id, has data, data
            assert reply[0] == 2 and reply[1] == 7
            result = f"answered {reply[3:].decode(errors='replace')}" if reply[2] else "unanswered"
            send(conn, varint(0) + b'\x0a\x08\x00\x04text\x00\x04done\x00')  # Login Disconnect, NBT text
        except (OSError, IndexError, AssertionError) as e:
            result = f"error {e!r}"
        finally:
            conn.close()
    open(sys.argv[2], "w").write(result + "\n")


main()
