from PyInstaller.utils.hooks import collect_all, copy_metadata

datas, binaries, hiddenimports = [], [], []
for package in ("paddle", "paddleocr", "paddlex", "cv2"):
    package_data, package_bins, package_imports = collect_all(package)
    datas += package_data
    binaries += package_bins
    hiddenimports += package_imports
# PaddleX checks distribution metadata for its ocr-core extra at runtime.
# recursive=True follows required dependencies, not optional extras.
for package in ("paddlepaddle", "paddleocr", "paddlex", "imagesize",
                "opencv-contrib-python", "pyclipper", "pypdfium2", "python-bidi", "shapely"):
    datas += copy_metadata(package, recursive=True)

analysis = Analysis([str(SPECPATH) + "/worker.py"], pathex=[str(SPECPATH)],
    binaries=binaries, datas=datas, hiddenimports=hiddenimports)
archive = PYZ(analysis.pure)
executable = EXE(archive, analysis.scripts, [], exclude_binaries=True,
    name="arthai-vision-worker", console=True, strip=False, upx=False)
bundle = COLLECT(executable, analysis.binaries, analysis.datas,
    name="arthai-vision-worker", strip=False, upx=False)
