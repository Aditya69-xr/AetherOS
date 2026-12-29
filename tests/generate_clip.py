"""Optional offline regeneration of the original silent Gxsink sample."""
from pathlib import Path
import subprocess
import imageio_ffmpeg
import numpy as np

output = Path(__file__).resolve().parents[1] / "crates/gx-video/dusk.ivf"
encoder = subprocess.Popen([imageio_ffmpeg.get_ffmpeg_exe(), "-loglevel", "error", "-y",
    "-f", "rawvideo", "-s", "320x180", "-pix_fmt", "rgb24", "-r", "20", "-i", "pipe:0",
    "-an", "-c:v", "libvpx", "-b:v", "180k", "-threads", "1", "-g", "40",
    "-auto-alt-ref", "0", "-lag-in-frames", "0", "-pix_fmt", "yuv420p", "-f", "ivf", str(output)],
    stdin=subprocess.PIPE)
rng = np.random.default_rng(120)
y, x = np.mgrid[:180,:320]
stars = rng.random(x.shape) > 0.996
for frame in range(160):
    t = frame / 20
    h = 117 - abs(y - 117)
    sky = np.stack([np.interp(h,[0,43,90,117], colors)
                    for colors in [(12,77,238,255),(15,41,86,170),(55,115,94,101)]], axis=2)
    sky[stars & (y < 62)] += 100 + 50*np.sin(x[stars & (y < 62),None]*0.3+t*3)
    r = np.hypot(x - 203 + t*3,h-69-t*3)
    sky += np.exp(-r[:,:,None]/38)*[112,51,4]
    sky[r<34] = [255,222,142]
    for j, color in enumerate([[169,65,105],[102,49,108],[54,37,91],[28,26,63]]):
        u = x + t*(4+j*6)
        line = 90+j*8 + 12*np.sin(u/41+j*3) + 6*np.sin(u/13) + 2*np.cos(u/5)+np.sin(u*1.6)
        sky[h>line] = color
    shimmer = np.sin(y*1.6 + t*4 + np.cos(x/17+y)) + np.sin(y*5-x/7+t*3)
    water = (y>117)
    a = np.clip(x+np.round(shimmer*(y-117)*0.16).astype(int),0,319)
    sky[water] = sky[y,a][water]*0.68+[6,8,26]
    sky[water & (abs(x-203+t*3+shimmer*15) < 19+(y-117)*0.22) & (shimmer>0.1)] = [252,133,86]
    for j in range(2):
        u = x + (38+j*22)*t
        edge = 172+j*9 - (x-160)**2/800 + 7*np.sin(u/24)+3*np.sin(u/7)+np.sin(u)
        sky[y>edge] = [[21,16,49],[9,10,29]][j]
    encoder.stdin.write(np.clip(sky,0,255).astype("uint8").tobytes())
encoder.stdin.close()
if encoder.wait():
    raise RuntimeError("encoding failed")

# Remux the original VP8 packets without transcoding.
subprocess.run([imageio_ffmpeg.get_ffmpeg_exe(), "-loglevel", "error", "-y",
                "-i", str(output), "-map", "0:v:0", "-c:v", "copy", "-an", "-bitexact",
                "-f", "webm", str(output.with_suffix(".webm"))], check=True)
