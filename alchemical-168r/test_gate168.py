import unittest,os,fcntl,copy
from gate168 import snapshot,verify_seal,seal
class Qualification(unittest.TestCase):
    def test_snapshot(self):
        fd=snapshot(b"original")
        try:
            self.assertEqual(os.read(fd,8),b"original")
            with self.assertRaises(OSError):os.pwrite(fd,b"changed",0)
            with self.assertRaises(OSError):os.ftruncate(fd,0)
            self.assertTrue(fcntl.fcntl(fd,fcntl.F_GET_SEALS)&fcntl.F_SEAL_WRITE)
        finally:os.close(fd)
    def test_seal(self):
        r={"schema":"ALCHEMICAL-168R:v1","authority":"HOLD","mutation_authorized":False,"report":"a"*64}
        s=seal(r);w={"receipt":r,"seal":s}
        self.assertEqual(verify_seal(w,s),r)
        x=copy.deepcopy(w);x["receipt"]["report"]="b"*64
        with self.assertRaisesRegex(ValueError,"SEAL_MISMATCH"):verify_seal(x,s)
        x["seal"]=seal(x["receipt"])
        with self.assertRaisesRegex(ValueError,"SEAL_MISMATCH"):verify_seal(x,s)
        self.assertEqual(verify_seal(x,x["seal"]),x["receipt"])
        x["receipt"]["mutation_authorized"]=True
        with self.assertRaisesRegex(ValueError,"RECEIPT_SCOPE"):verify_seal(x,x["seal"])
if __name__=="__main__":unittest.main()
