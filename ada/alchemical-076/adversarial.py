import copy,itertools,json
from custody import evaluate,EXPECTED,ROLES
parent='a'*64
base=[dict(role=r,digest=EXPECTED[r],sequence=1083,parent=parent,source='source-'+r,domain='shared') for r in ROLES]
counts={'match':0,'reject':0}
def check(rows,decision,highwater=1082,prev=parent):
    x=evaluate(rows,highwater,prev)
    assert x['decision']==decision,x
    assert x['authority']=='HOLD' and x['custody']=='UNVERIFIED',x
    counts['match' if decision=='STRUCTURAL_MATCH' else 'reject']+=1
    return x
original=check(base,'STRUCTURAL_MATCH')
for p in itertools.permutations(base):
    assert check(list(p),'STRUCTURAL_MATCH')['record_sha256']==original['record_sha256']
for labels in itertools.product(range(3),repeat=3):
    rows=copy.deepcopy(base)
    for r,n in zip(rows,labels):r['domain']='declared-'+str(n)
    assert check(rows,'STRUCTURAL_MATCH')['declared_domains']==len(set(labels))
for i in range(3):
    for k in base[i]:
        rows=copy.deepcopy(base);del rows[i][k];check(rows,'REJECT')
    for field,values in [('digest',['0'*64,None,1]),('sequence',[1082,1084,True,'1083']),('parent',['b'*64,'',None]),('role',['fake',ROLES[(i+1)%3]]),('source',['',base[(i+1)%3]['source']]),('domain',['',None])]:
        for value in values:
            rows=copy.deepcopy(base);rows[i][field]=value;check(rows,'REJECT')
    rows=copy.deepcopy(base);rows[i]['authority']='GO';check(rows,'REJECT')
    check(base[:i]+base[i+1:],'REJECT')
    for j in range(64):
        rows=copy.deepcopy(base);d=rows[i]['digest'];rows[i]['digest']=d[:j]+('0' if d[j]!='0' else '1')+d[j+1:];check(rows,'REJECT')
for hw in [-1,True,'1082',1081,1083]:check(base,'REJECT',hw)
for p in [None,'','A'*64,'b'*64]:check(base,'REJECT',prev=p)
for rows in [None,{},[],base+base[:1],[None]*3]:check(rows,'REJECT')
print(json.dumps({**counts,'authority':'HOLD','custody':'UNVERIFIED'}))
