"""Observation-only three-role custody policy. Never grants operational authority."""
import hashlib,json
ROLES=('binary','numerical','temporal')
EXPECTED={
 'binary':'a0f3e90493b0ec25fcbbb19ac46be008be0f041c6e9b33d4d947710b0404654f',
 'numerical':'2613119fa9a798909408a30947fdfdd1014b46c8613fc1d5d97b90d871a04420',
 'temporal':'68a8c73faa08aaf505452e37dd3d60e01d94dd89d17dde016ed691a496a5b122'}
def evaluate(records, highwater, previous_digest):
    result={'authority':'HOLD','custody':'UNVERIFIED','decision':'REJECT'}
    if type(highwater) is not int or highwater<0:return result
    if not isinstance(previous_digest,str) or len(previous_digest)!=64 or any(c not in '0123456789abcdef' for c in previous_digest):return result
    if not isinstance(records,list) or len(records)!=3:return result
    fields={'role','digest','sequence','parent','source','domain'}
    if any(not isinstance(r,dict) or set(r)!=fields for r in records):return result
    if any(not all(isinstance(r[k],str) and r[k] for k in fields-{'sequence'}) or type(r['sequence']) is not int for r in records):return result
    if {r['role'] for r in records}!=set(ROLES):return result
    if any(r['digest']!=EXPECTED[r['role']] or r['sequence']!=highwater+1 or r['parent']!=previous_digest for r in records):return result
    if len({r['source'] for r in records})!=3:return result
    canonical=json.dumps(sorted(records,key=lambda r:r['role']),sort_keys=True,separators=(',',':')).encode()
    result.update(decision='STRUCTURAL_MATCH',sequence=highwater+1,record_sha256=hashlib.sha256(canonical).hexdigest(),declared_domains=len({r['domain'] for r in records}))
    # Domain strings and source names are declarations, never proof of independence.
    return result
