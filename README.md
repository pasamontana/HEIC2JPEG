# HEIC2JPEG 1.0.0

Windows x64, Rust, JPEG quality 95. Put heic2jpeg.exe beside HEIC files and run. Output: JPEG/*.jpg. No recursion; existing output is skipped. Only primary HEIF image is exported. Unicode paths supported.

## Build on GitHub (including from macOS)
1. Create a GitHub repository and upload the project including hidden .github and .cargo directories (git push is recommended).
2. Open Actions → Build Windows x64 → Run workflow (push also triggers build).
3. Download the HEIC2JPEG-Windows-x64 artifact from a successful run and extract the EXE.

## Build locally on Windows
Install Visual Studio Build Tools (Desktop development with C++), Rust MSVC and vcpkg. In PowerShell:
```powershell
$env:VCPKG_ROOT = 'C:\vcpkg'
$env:VCPKGRS_TRIPLET = 'x64-windows-static'
& "$env:VCPKG_ROOT\vcpkg.exe" install libheif:x64-windows-static
cargo build --release --target x86_64-pc-windows-msvc
```
Output: target/x86_64-pc-windows-msvc/release/heic2jpeg.exe.

## Limitations / verification
Source only: build and runtime have not been tested. vcpkg default features and transitive static linking must be verified on Windows. Check EXE imports using dumpbin /dependents (only Windows system DLLs should remain), and test on a clean Windows machine without HEIF codecs. Test iPhone images, portrait orientation, GPS/date EXIF, Unicode paths, corrupt input and repeat runs. EXIF is copied with orientation reset and original thumbnail detached; malformed/oversized EXIF yields a visible warning. EXIF-only orientation not represented by HEIF transforms may need additional handling. HDR, ICC profiles, auxiliary images, XMP and Live Photo video are not preserved. JPEG is 8-bit and lossy. Existing output is never overwritten; interrupted writes may leave partial files. Delete those before retrying. Dependencies are not locked; first successful build should commit Cargo.lock and pin vcpkg revision.

## Distribution
libheif and libde265 are LGPL libraries; static distribution requires compliance with applicable license and relinking requirements. Review licenses of all resolved dependencies and HEVC patent obligations before distributing publicly. This source project is not a verified distributable binary.
