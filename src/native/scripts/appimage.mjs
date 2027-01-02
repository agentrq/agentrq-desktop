// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { execFileSync } from 'node:child_process'
import { appendFileSync, copyFileSync, mkdirSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join, relative } from 'node:path'
import { notices } from './licenses.mjs'

// Binary packages, not entire source trees. For example colord's library
// and daemon have different terms. Keep the full distribution notices too.
const libraries = {
  'LGPL-2+': [
    'dconf-gsettings-backend', 'libatk-bridge2.0-0t64', 'libatk1.0-0t64', 'libatspi2.0-0t64',
    'libavahi-client3', 'libavahi-common3', 'libgstreamer-gl1.0-0', 'libgstreamer-plugins-base1.0-0',
    'libgstreamer1.0-0', 'libgudev-1.0-0', 'libkeyutils1', 'librsvg2-2', 'librsvg2-common',
  ],
  'LGPL-2+ and LGPL-2.1+': [
    'glib-networking', 'libgdk-pixbuf-2.0-0', 'libgtk-3-0t64', 'libgtk-3-common',
    'libpango-1.0-0', 'libpangocairo-1.0-0', 'libpangoft2-1.0-0', 'libsoup-3.0-0',
  ],
  'LGPL-2.1+': [
    'libblkid1', 'libcolord2', 'libdatrie1', 'libenchant-2-2', 'libgcrypt20', 'libglib2.0-0t64',
    'libgnutls30t64', 'libmanette-0.2-0', 'libmount1', 'libproxy1v5', 'librtmp1', 'libsecret-1-0',
    'libsystemd0', 'libtasn1-6', 'libthai0', 'libudev1',
  ],
  'LGPL-2.1+ with OpenSSL exception': ['libssh-4'],
  'LGPL-2.1': ['libseccomp2'],
  'LGPL-2.1 or MPL-1.1': ['libcairo-gobject2', 'libcairo2'],
  'LGPL-2.1+ or MPL-1.1 or GPL-2+': ['libgraphite2-3'],
  'LGPL-2.1+ or MPL-1.1+ or GPL-2+': ['libhyphen0'],
  'LGPL-2.1+ or MPL-2.0': ['libglycin-2-0'],
  'LGPL-3+': ['libcloudproviders0'],
  'LGPL-3+ or GPL-2+': ['libdw1t64', 'libelf1t64', 'libhogweed6t64', 'libidn2-0', 'libnettle8t64', 'libunistring5'],
  'BSD and LGPL (see WebKit copyright)': ['libjavascriptcoregtk-4.1-0', 'libwebkit2gtk-4.1-0'],
  'GPL-3+ with GCC Runtime Library Exception 3.1': ['libatomic1'],
  'AFL-2.1 or GPL-2+, Expat and Tcl-BSD': ['libdbus-1-3'],
  'Apache-2.0': ['libabsl20240722', 'libgav1-1', 'libhwy1t64', 'liblerc4', 'libssl3t64'],
  'Apache-2.0 with CUPS exceptions': ['libcups2t64'],
  'BSD or GPL-2': ['libcap2', 'libzstd1'],
  'BSD-2-Clause': ['libaom3', 'libavif16', 'libdav1d7', 'librav1e0.7'],
  'BSD-3-Clause': ['libyuv0'],
  'BSD-3-Clause-Clear': ['libsvtav1enc2'],
  'BSD-3-Clause or GPL-3.0 or HIDAPI': ['libhidapi-hidraw0'],
  'BSD and related notices': [
    'libbsd0', 'libbz2-1.0', 'libjpeg-turbo8', 'libjpeg62-turbo', 'libjxl0.11', 'liblz4-1',
    'libmd0', 'liborc-0.4-0t64', 'libp11-kit0', 'libpcre2-8-0', 'libsasl2-2', 'libsharpyuv0',
    'libssh2-1t64', 'libwebp7', 'libwebpdemux2', 'libwebpmux3',
  ],
  'MIT/X11 and related notices': [
    'libbrotli1', 'libdeflate0', 'libduktape207', 'libepoxy0', 'libevdev2', 'libffi8',
    'libharfbuzz-icu0', 'libicu74', 'libicu76', 'libicu78', 'liblcms2-2', 'libnghttp2-14',
    'libnghttp3-9', 'libngtcp2-16', 'libngtcp2-crypto-gnutls8',
    'libpixman-1-0', 'libpsl5t64', 'libunwind8', 'libwayland-cursor0', 'libwayland-egl1',
    'libwayland-server0', 'libxau6', 'libxcb-render0', 'libxcb-shm0', 'libxcb-xkb1',
    'libxcomposite1', 'libxcursor1', 'libxdamage1', 'libxdmcp6', 'libxext6', 'libxfixes3',
    'libxi6', 'libxinerama1', 'libxkbcommon-x11-0', 'libxkbcommon0', 'libxml2', 'libxml2-16',
    'libxrandr2', 'libxrender1', 'libxres1', 'libxslt1.1',
  ],
  'MIT Kerberos': ['libgssapi-krb5-2', 'libk5crypto3', 'libkrb5-3', 'libkrb5support0'],
  'OpenLDAP-2.8': ['libldap2'],
  'curl': ['libcurl3t64-gnutls'],
  'libpng': ['libpng16-16t64'],
  'Public domain': ['libselinux1', 'libsqlite3-0'],
}

function query(...args) {
  return execFileSync('dpkg-query', args, { encoding: 'utf8', maxBuffer: 16 * 1024 * 1024 }).trimEnd().split('\n')
}

// linuxdeploy flattens directories, follows symlinks and patches RPATH.
// Resolve each installed name back to the runtime package, including modules
// copied by the GTK plugin without a corresponding usr/share/doc directory.
function installed(files) {
  const paths = new Map()
  for (const line of query('-S', ...files.map(file => '*/' + file))) {
    const file = line.split(': ')[1]
    if (!/^\/(usr\/)?(lib|libexec)\//.test(file)) continue
    const arch = file.match(/\/([^/]+)-linux-gnu\//)?.[1]
    if (arch && arch !== (process.arch === 'arm64' ? 'aarch64' : 'x86_64')) continue
    const path = realpathSync(file)
    const name = basename(file)
    if (paths.has(name) && paths.get(name) !== path) throw Error('Ambiguous library ' + name)
    paths.set(name, path)
  }
  const owners = new Map()
  for (const line of query('-S', ...new Set(paths.values()))) {
    const [owner, file] = line.split(': ')
    owners.set(file, owner.split(':')[0])
  }
  const info = new Map()
  for (const row of query('-W', '-f=${Package}\t${Version}\t${source:Package}\t${source:Version}\\n', ...new Set(owners.values()))) {
    const [pkg, version, source, revision] = row.split('\t')
    info.set(pkg, { pkg, version, source, revision })
  }
  return new Map([...paths].map(([name, path]) => [name, info.get(owners.get(path))]))
}

export function inventory(files, packages, distro) {
  if (!['debian', 'ubuntu'].includes(distro)) throw Error('Unknown package source for ' + distro)
  const groups = new Map()
  for (const file of files) {
    const entry = packages.get(basename(file))
    // Ubuntu 24.04 ships the public domain liblzma. Debian 13 ships the 0BSD version.
    const license = entry?.pkg === 'liblzma5'
      ? (/^5\.[0-4]\./.test(entry.version) ? 'Public domain' : '0BSD')
      : Object.keys(libraries).find(label => libraries[label].includes(entry?.pkg))
    if (!license) throw Error('Unreviewed AppImage library ' + file + ' (' + (entry?.pkg || 'unknown owner') + ')')
    const { pkg, version, source, revision } = entry
    const url = distro === 'ubuntu' ? 'https://launchpad.net/ubuntu/+source/' : 'https://snapshot.debian.org/package/'
    const link = url + source + '/' + encodeURIComponent(revision)
    if (!groups.has(pkg)) groups.set(pkg, [pkg + ' ' + version + ' — ' + license + ' — Source: ' + link])
    groups.get(pkg).push('  ' + file)
  }
  return groups
}

export function prepareAppDir(dir, product, lookup = installed, share = '/usr/share') {
  const files = []
  const lib = join(dir, 'usr/lib')
  for (const file of readdirSync(lib, { recursive: true }).sort()) {
    // GTK's TIFF loader can use the system libtiff.so.6. Ubuntu's copy
    // depends on libjbig.so.0. Keep the loader and its cache entry intact.
    if (/^lib(tiff|jbig)\.so(\.|$)/.test(basename(file)) || file.endsWith('.a')) {
      rmSync(join(lib, file))
    } else if (/\.so(\.|$)|WebKit(Web|Network)Process$/.test(file)) {
      files.push(file)
    }
  }
  if (!files.length) throw Error('Empty AppImage library inventory')
  const distro = readFileSync('/etc/os-release', 'utf8').match(/^ID="?([\w-]+)/m)[1]
  // Query the original module path, so a GTK 4 installation cannot be
  // mistaken for GTK 3's identically named print backend.
  const originals = files.map(file => relative(lib, realpathSync(join(lib, file))))
  const groups = inventory(files, lookup([...new Set(originals)]), distro)
  const lines = ['', 'AppImage shared libraries and WebKit helpers (paths under usr/lib)',
    'Package copyright files are under usr/share/doc/<package>/copyright.',
    'References to /usr/share/common-licenses resolve under usr/share/common-licenses in this image.', '']
  const common = new Set(['LGPL-2', 'LGPL-2.1', 'LGPL-3', 'GPL-3'])
  // Replace linuxdeploy's incomplete set, including stale notices for removed libraries.
  const docs = join(dir, 'usr/share/doc')
  rmSync(docs, { force: true, recursive: true })
  for (const pkg of [...groups.keys()].sort()) {
    const copyright = join('doc', pkg, 'copyright')
    const text = readFileSync(join(share, copyright), 'utf8')
    if (!text.trim()) throw Error('Empty copyright for ' + pkg)
    for (const [, name] of text.matchAll(/\/usr\/share\/common-licenses\/([\w-]+(?:\.\d+)*)/g)) common.add(name)
    mkdirSync(join(docs, pkg), { recursive: true })
    copyFileSync(join(share, copyright), join(dir, 'usr/share', copyright))
    lines.push(...groups.get(pkg))
  }

  const dest = join(dir, 'usr/share/common-licenses')
  mkdirSync(dest, { recursive: true })
  for (const name of common) {
    // Copy the contents of the distribution's GPL, LGPL and GFDL aliases too.
    const path = join(share, 'common-licenses', name)
    const text = readFileSync(path, 'utf8')
    if (!text.trim()) throw Error('Empty licence ' + name)
    copyFileSync(path, join(dest, name))
    lines.push('', name, text)
  }
  const file = join(lib, product, notices)
  if (!readFileSync(file, 'utf8').trim()) throw Error('Empty ' + file)
  appendFileSync(file, lines.join('\n'))
}

// Keep Tauri's runtime and launcher. Only the final filesystem is signed.
export function finishAppImage(dir, product) {
  const appDir = join(dir, product + '.AppDir')
  prepareAppDir(appDir, product)
  const image = join(dir, readdirSync(dir).find(file => file.endsWith('.AppImage')))
  const offset = Number(execFileSync(image, ['--appimage-offset'], { encoding: 'utf8' }))
  const original = readFileSync(image)
  if (!Number.isSafeInteger(offset) || offset <= 0 || original.toString('ascii', offset, offset + 4) !== 'hsqs') {
    throw Error('Missing AppImage SquashFS header')
  }
  const archive = join(dir, 'filesystem.squashfs')
  execFileSync('mksquashfs', [appDir, archive, '-comp', 'zstd', '-noappend', '-all-root', '-no-progress', '-quiet'], { stdio: 'inherit' })
  writeFileSync(image, original.subarray(0, offset))
  appendFileSync(image, readFileSync(archive))
  return image
}
