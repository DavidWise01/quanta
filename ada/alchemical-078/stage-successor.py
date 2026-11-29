import pathlib,os,subprocess
root=pathlib.Path(os.environ['RUNNER_TEMP'])/'alchemical'
overlay=subprocess.check_output(['git','show','a12054dd03600ba65e37ee9a4cb6182a7a17f919:ada/alchemical-078/sha256-successor.rs'])
assert subprocess.check_output(['git','hash-object','--stdin'],input=overlay).decode().strip()=='bb443876ace7cc02327339108067ddf08a9fa89b'
p=root/'src/receipt.rs'
s=p.read_text()
a=s.index('pub fn sha256(')
b=s.index('#[derive(Default,Debug)]',a)
assert '/usr/bin/sha256sum' in s[a:b]
replacement=overlay.decode().replace('mod tests {','mod sha256_successor_tests {')
p.write_bytes((s[:a]+replacement+'\n'+s[b:]).encode())
manifest=root/'Cargo.toml'
m=manifest.read_text()
assert '[dependencies]' not in m or m.count('[dependencies]')==1
if '[dependencies]' in m:
    m=m.replace('[dependencies]','[dependencies]\nsha2 = "=0.10.9"\n',1)
else:
    m+='\n[dependencies]\nsha2 = "=0.10.9"\n'
manifest.write_bytes(m.encode())
print('OVERLAY_STAGED; FROZEN_CAPSULE_UNCHANGED')
