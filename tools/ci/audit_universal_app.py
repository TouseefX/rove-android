import hashlib, io, os, urllib.request, zipfile

url = 'https://setup.rbxcdn.com/version-2c6fd5e09aaf4cfa-extracontent-models.zip'
request = urllib.request.Request(url, headers={'User-Agent': 'rustudio-content-audit'})
with urllib.request.urlopen(request, timeout=60) as response:
    data = response.read(40 * 1024 * 1024 + 1)
if len(data) > 40 * 1024 * 1024:
    raise ValueError('archive exceeds audit limit')
print(f'::notice::archive bytes: {len(data)}')
archive_sha256 = hashlib.sha256(data).hexdigest()
print(f'::notice::archive sha256: {archive_sha256}')
if archive_sha256 != '0496439a08a1c66cc212dedc8bfaa1ff193767c2e51192a87b73fac22b8c66fd':
    raise ValueError('archive does not match the pinned Player SHA-256')
manifest_md5 = '9cadb719ff9d047b3a7d19ceb1304a17'
if hashlib.md5(data).hexdigest() != manifest_md5:
    raise ValueError('archive does not match the pinned Player manifest')
print('::notice::archive matches the pinned Player manifest')
with zipfile.ZipFile(io.BytesIO(data)) as archive:
    # The Player deployment can also ship an in-experience patch. Do not
    # infer its contents from UniversalApp or copy it over Studio's files.
    experience = [info for info in archive.infolist()
                  if not info.is_dir() and any(term in info.filename.lower()
                      for term in ('datamodelpatch', 'corescript', 'inexperience'))]
    print(f'::notice::Player in-experience candidate entries: {len(experience)}')
    for info in experience[:40]:
        if info.file_size > 32 * 1024 * 1024:
            raise ValueError('Player in-experience entry exceeds audit limit')
        content = archive.read(info)
        digest = hashlib.sha256(content).hexdigest()
        print(f'::notice::Player entry: {info.filename} bytes: {len(content)} sha256: {digest}')
        if info.filename.replace('\\', '/') == 'InExperience/InExperience.rbxm':
            if digest != 'bd4352c4c984fa5b267a84ccfbdb267acc468aa5ea01ecf03d4d30e8c18a8bcd':
                raise ValueError('Player InExperience model does not match the pinned hash')
            if path := os.environ.get('RUSTUDIO_IN_EXPERIENCE_TEST_MODEL'):
                with open(path, 'wb') as dest:
                    dest.write(content)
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
        digest = hashlib.sha256(content).hexdigest()
        print(f'::notice::entry: {info.filename} bytes: {len(content)} sha256: {digest}')
        if info.filename.replace('\\', '/') == 'UniversalApp/UniversalApp.rbxm':
            if digest != 'f67ad29ed3fc68bb872dfa059ad9cc7c329771c44d58a2a73865527947912003':
                raise ValueError('Player app model does not match the pinned hash')
            if path := os.environ.get('RUSTUDIO_UNIVERSAL_APP_TEST_MODEL'):
                with open(path, 'wb') as dest:
                    dest.write(content)
        if 'checksum' in info.filename.lower() and len(content) <= 256:
            print(f'::notice::checksum bytes (hex): {content.hex()}')
