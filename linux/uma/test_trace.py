import unittest
from bench import parse, summary


class Capture(unittest.TestCase):
    def setUp(self):
        self.frames = [dict(seq=i,t_us=i*30000,dt_us=30000,fg=0,xefg=0,
            workers=2,busy_us=30000,submits=3,upload_bytes=128) for i in range(5)]

    def test_log(self):
        f,m,c = parse(['2026-12-14T02:51:45Z INFO UMA_FRAME seq=4 token=42 dt_us=10000',
                       'INFO UMA_MEMORY seq=4 host_bytes=88','INFO UMA_CONFIG console=Xbox Series S'])
        self.assertEqual((f[0]['seq'],f[0]['token'],m[0]['host_bytes'],len(c)),(4,42,88,1))

    def test_window(self):
        s=summary(self.frames,.06,.06)
        self.assertEqual((s['intervals'],s['p95_ms'],s['translator_busy_ratio']),(2,30,.5))
        self.assertEqual(s['queue_submits_per_second'],100)

    def test_reject_incomplete_or_generated(self):
        for bad in [[],self.frames[::2],self.frames[:1]+[dict(self.frames[1],fg=1)],
                    self.frames[:1]+[dict(self.frames[1],xefg=1)]]:
            with self.assertRaises(ValueError):
                summary(bad)


if __name__=='__main__':
    unittest.main()
