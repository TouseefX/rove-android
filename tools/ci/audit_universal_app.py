import hashlib, io, urllib.request, zipfile

url = 'https://setup.rbxcdn.com/version-2c6fd5e09aaf4cfa-extracontent-models.zip'
request = urllib.request.Request(url, headers={'User-Agent': 'rustudio-content-audit'})
with urllib.request.urlopen(request, timeout=60) as response:
    data = response.read(40 * 1024 * 1024 + 1)
if len(data) > 40 * 1024 * 1024:
    raise ValueError('archive exceeds audit limit')
print(f'::notice::archive bytes: {len(data)}')
print(f'::notice::archive sha256: {hashlib.sha256(data).hexdigest()}')
manifest_md5 = '9cadb719ff9d047b3a7d19ceb1304a17'
if hashlib.md5(data).hexdigest() != manifest_md5:
    raise ValueError('archive does not match the pinned Player manifest')
print('::notice::archive matches the pinned Player manifest')
with zipfile.ZipFile(io.BytesIO(data)) as archive:
    found = [info for info in archive.infolist()
             if info.filename.replace('\\', '/').lower().startswith('universalapp/')]
    if not found:
        raise ValueError('UniversalApp directory missing')
    for info in found:
        if info.is_dir():
            continue
        if info.file_size > 32 * 1024 * 1024:
            raise ValueError('entry exceeds audit limit')
        content = archive.read(info)
        print(f'::notice::entry: {info.filename} bytes: {len(content)} sha256: {hashlib.sha256(content).hexdigest()}')
        if 'checksum' in info.filename.lower() and len(content) <= 256:
            print(f'::notice::checksum bytes (hex): {content.hex()}')
