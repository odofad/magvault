import sqlite3,sys,hashlib,os
db,folder,root=sys.argv[1:4]
c=sqlite3.connect(f"file:{db}?immutable=1",uri=True)
u=c.execute("select uuid from mags where folder=?",(folder,)).fetchone()[0]
ok=bad=miss=0
for p,h,s in c.execute("select path,sha256,size from files where mag_uuid=?",(u,)):
    f=os.path.join(root,p)
    if not os.path.exists(f): miss+=1; print("MISSING",p); continue
    d=hashlib.sha256(open(f,"rb").read()).hexdigest()
    if d==h: ok+=1
    else: bad+=1; print("DIFF",p)
print(f"{folder}: {ok} same, {bad} different, {miss} missing")
