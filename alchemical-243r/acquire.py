"""Observe original 242R artifact; derive only its reported commitments."""
import sys,pathlib,zipfile,json,re,hashlib
def need(x,s):
    if not x:raise ValueError(s)
p=pathlib.Path(sys.argv[1]);out=pathlib.Path(sys.argv[2])
need(p.stat().st_size<=16*1024*1024,"ZIP_LIMIT")
with zipfile.ZipFile(p) as z:
    entries=z.infolist()
    expected={"report242.txt","acquisition241.json",*(f"succession242/{i:04}.json" for i in range(32512,32768))}
    need(len(entries)==258 and set(z.namelist())==expected and sum(x.file_size for x in entries)<=8*1024*1024,"INVENTORY")
    report=z.read("report242.txt").decode();a=json.loads(z.read("acquisition241.json"))
    native=re.findall(r"PASS: 256 transitions, 768 mutation rejections, 32512 final historical proofs; root ([0-9a-f]{64}); receipt head ([0-9a-f]{64}); HOLD",report)
    python=re.findall(r"PASS: 256 persistent transitions ([0-9a-f]{64}) ([0-9a-f]{64})",report)
    need(len(native)==1 and native==python,"REPORT_PARITY")
    ledger=a["ledger_sha256"];need(bool(re.fullmatch("[0-9a-f]{64}",ledger)),"LEDGER")
    first=json.loads(z.read("succession242/32512.json"));initial=first["previous_root"];need(bool(re.fullmatch("[0-9a-f]{64}",initial)) and first["previous_receipt"]==initial,"INITIAL")
    terminal,head=native[0];last=z.read("succession242/32767.json");need(hashlib.sha256(last).hexdigest()==head and json.loads(last)["successor_root"]==terminal,"TERMINAL")
    out.mkdir();d=out/"receipts";d.mkdir()
    for i in range(32512,32768):
        b=z.read(f"succession242/{i:04}.json");need(len(b)<=4096,"RECEIPT_LIMIT")
        (d/f"{i:04}.json").write_bytes(b)
    (out/"anchors.txt").write_text(f"{ledger} {initial} {terminal} {head}\n")
print("PASS: original 242R artifact inventory and reported commitments acquired")
