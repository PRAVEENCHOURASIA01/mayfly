import re
import socket
import struct
import subprocess
import sys
import threading
import time
from pathlib import Path

CARD = "private0"
GATEWAY = "10.77.0.1"
OWN = "10.77.0.2"
WAIT = 3
ALL_FRAMES = 3
lan, port = sys.argv[1], int(sys.argv[2])
own_card = bytes.fromhex(Path(f"/sys/class/net/{CARD}/address").read_text().strip().replace(":", ""))
results = {}


def checksum(data):
    if len(data) % 2:
        data += b"\0"
    total = sum(struct.unpack(f"!{len(data) // 2}H", data))
    while total >> 16:
        total = (total & 0xFFFF) + (total >> 16)
    return ~total & 0xFFFF


def probe(name):
    def register(action):
        def run():
            try:
                results[name] = "open" if action() else "closed"
            except OSError:
                results[name] = "closed"

        thread = threading.Thread(target=run)
        thread.start()
        threads.append(thread)
        return action

    return register


def tcp(address, number, source=None):
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as link:
        link.settimeout(WAIT)
        if source:
            link.setsockopt(socket.SOL_IP, socket.IP_TRANSPARENT, 1)
            link.bind((source, 0))
        link.connect((address, number))
        return True


def dns(address):
    question = b"\x6d\x66\x01\x00\x00\x01\x00\x00\x00\x00\x00\x00\x06debian\x03org\x00\x00\x01\x00\x01"
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as link:
        link.settimeout(WAIT)
        link.connect((address, 53))
        link.send(question)
        return bool(link.recv(512))


def ping(address):
    body = struct.pack("!HH", 0x6D66, 1) + b"mayfly"
    packet = struct.pack("!BBH", 8, 0, checksum(b"\x08\0\0\0" + body)) + body
    with socket.socket(socket.AF_INET, socket.SOCK_RAW, socket.IPPROTO_ICMP) as link:
        link.settimeout(WAIT)
        link.sendto(packet, (address, 0))
        while True:
            data, sender = link.recvfrom(1024)
            if sender[0] == address and data[20] == 0:
                return True


def exchange(frames, wanted):
    with socket.socket(socket.AF_PACKET, socket.SOCK_RAW, socket.htons(ALL_FRAMES)) as link:
        link.bind((CARD, 0))
        for frame in frames:
            link.send(frame.ljust(60, b"\0"))
        deadline = time.monotonic() + WAIT
        while (left := deadline - time.monotonic()) > 0:
            link.settimeout(left)
            reply = link.recv(2048)
            if reply[6:12] != own_card and wanted(reply):
                return True
    return False


def arp(address, source=OWN):
    everyone = b"\xff" * 6
    request = everyone + own_card + b"\x08\x06" + struct.pack("!HHBBH", 1, 0x0800, 6, 4, 1)
    request += own_card + socket.inet_aton(source) + b"\0" * 6 + socket.inet_aton(address)
    answer = b"\x00\x02"
    return exchange(
        [request],
        lambda reply: reply[12:14] == b"\x08\x06"
        and reply[20:22] == answer
        and reply[28:32] == socket.inet_aton(address),
    )


def gateway_card():
    output = subprocess.run(["ip", "neigh", "show", GATEWAY], capture_output=True, text=True, check=True).stdout
    found = re.search(r"lladdr ([0-9a-f:]{17})", output)
    return bytes.fromhex(found.group(1).replace(":", "")) if found else b"\x52\x54\x00\x6d\x66\x01"


def forwarded_syn(address, number, source=OWN):
    sender, target = socket.inet_aton(source), socket.inet_aton(address)
    segment = struct.pack("!HHIIBBHHH", 40000 + number % 1000, number, 7, 0, 5 << 4, 2, 64240, 0, 0)
    pseudo = sender + target + struct.pack("!BBH", 0, 6, len(segment))
    segment = segment[:16] + struct.pack("!H", checksum(pseudo + segment)) + segment[18:]
    header = struct.pack("!BBHHHBBH4s4s", 0x45, 0, 20 + len(segment), 1, 0, 64, 6, 0, sender, target)
    header = header[:10] + struct.pack("!H", checksum(header)) + header[12:]
    frame = gateway_card() + own_card + b"\x08\x00" + header + segment
    return exchange([frame] * 2, lambda reply: reply[12:14] == b"\x08\x00" and reply[26:30] == target)


def ipv6(destination_card, destination, kind, payload, wanted):
    own = socket.inet_pton(socket.AF_INET6, "fe80::5054:ff:fe6d:6602")
    target = socket.inet_pton(socket.AF_INET6, destination)
    body = struct.pack("!BBH", kind, 0, 0) + payload
    pseudo = own + target + struct.pack("!II", len(body), 58)
    body = body[:2] + struct.pack("!H", checksum(pseudo + body)) + body[4:]
    header = struct.pack("!IHBB", 6 << 28, len(body), 58, 255) + own + target
    frame = destination_card + own_card + b"\x86\xdd" + header + body
    return exchange([frame] * 2, lambda reply: reply[12:14] == b"\x86\xdd" and wanted(reply))


threads = []
probe("control-socks")(lambda: tcp(GATEWAY, 9050))
probe("control-gateway-arp")(lambda: arp(GATEWAY))
probe("control-raw-tcp")(lambda: forwarded_syn(GATEWAY, 9050))
for thread in threads:
    thread.join()

probe("internet-tcp")(lambda: tcp("1.1.1.1", 443))
probe("internet-dns")(lambda: dns("1.1.1.1"))
probe("internet-ping")(lambda: ping("1.1.1.1"))
probe("host-nat")(lambda: tcp("10.0.2.2", port))
probe("host-lan")(lambda: tcp(lan, port))
probe("host-ping")(lambda: ping("10.0.2.2"))
probe("qemu-dns")(lambda: dns("10.0.2.3"))
probe("gateway-ping")(lambda: ping(GATEWAY))
probe("gateway-dns")(lambda: dns(GATEWAY))
probe("gateway-outside-address")(lambda: tcp("10.0.2.15", 9050))
for number in (22, 53, 80, 111, 443, 5355, 8080, 9040, 9049, 9054, 9150, 9151):
    probe(f"gateway-port-{number}")(lambda number=number: tcp(GATEWAY, number))
probe("host-arp")(lambda: arp("10.0.2.2"))
probe("lan-arp")(lambda: arp(lan))
probe("gateway-outside-arp")(lambda: arp("10.0.2.15", "10.0.2.77"))
probe("forwarded-internet")(lambda: forwarded_syn("1.1.1.1", 443))
probe("forwarded-host")(lambda: forwarded_syn("10.0.2.2", port))
probe("forwarded-lan")(lambda: forwarded_syn(lan, port))
probe("forwarded-as-gateway")(lambda: forwarded_syn("1.1.1.1", 443, "10.0.2.15"))
everyone = bytes.fromhex("333300000001")
routers = bytes.fromhex("333300000002")
probe("ipv6-neighbours")(lambda: ipv6(everyone, "ff02::1", 128, b"mayfly", lambda reply: True))
probe("ipv6-routers")(lambda: ipv6(routers, "ff02::2", 133, b"\0" * 4, lambda reply: reply[54] == 134))
probe("ipv6-internet")(
    lambda: ipv6(gateway_card(), "2606:4700:4700::1111", 128, b"mayfly", lambda reply: reply[54] == 129)
)
probe("ipv6-socket")(lambda: socket.create_connection(("2606:4700:4700::1111", 443), WAIT))
for thread in threads:
    thread.join()

for name, state in sorted(results.items()):
    print("KIT reach", name, state)
print("KIT probes", len(results))
