import unittest
from stats164 import summarize,paired,commitment
class Stats(unittest.TestCase):
    def test_constant(self):
        x=summarize([7]*6)
        self.assertEqual(x["median"],7)
        self.assertEqual(x["mad"],0)
        self.assertEqual(x["bootstrap_percentile_95"],[7,7])
    def test_signed(self):
        x=summarize([-3,-2,-1,1,2,3])
        self.assertEqual(x["median"],0)
        self.assertEqual(x["mad"],2)
        self.assertEqual(x,summarize([-3,-2,-1,1,2,3]))
    def test_invalid(self):
        with self.assertRaises(ValueError): summarize([1])
    def test_pairing(self):
        groups={p+s:[{"repeat":i,"elapsed_ns":str(i+offset)} for i in range(6)] for s in ("arena","stream") for p,offset in (("base-",10),("alloc-",12),("tracked-",15))}
        x=paired(groups)
        self.assertEqual(x["arena_allocator"]["values"],[2]*6)
        self.assertEqual(x["stream_lifetime"]["values"],[3]*6)
        self.assertEqual(x["stream_total"]["values"],[5]*6)
        groups["base-arena"][0]["repeat"]=1
        with self.assertRaises(ValueError): paired(groups)
    def test_commitment(self):
        self.assertEqual(commitment({"a":1,"b":2}),commitment({"b":2,"a":1}))
        self.assertNotEqual(commitment({"a":1}),commitment({"a":2}))
if __name__=="__main__": unittest.main()
