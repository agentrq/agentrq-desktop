// Copyright 2027 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import assert from 'node:assert/strict'
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join } from 'node:path'
import test from 'node:test'
import { execFileSync } from 'node:child_process'
import { finishAppImage, inventory, prepareAppDir } from './scripts/appimage.mjs'
import { notices } from './scripts/licenses.mjs'

const gtk = { pkg: 'libgtk-3-0t64', source: 'gtk+3.0', version: '3.24-1+b1', revision: '3.24-1' }

test('AppImage inventory uses source versions and rejects missing and unreviewed owners', () => {
  const files = ['gtk-3.0/printbackends/libprintbackend-file.so']
  const owners = new Map([['libprintbackend-file.so', gtk]])
  const text = inventory(files, owners, 'ubuntu').get(gtk.pkg).join('\n')
  assert.match(text, /libgtk-3-0t64 3.24-1\+b1 — LGPL/)
  assert.ok(text.includes('https://launchpad.net/ubuntu/+source/gtk+3.0/3.24-1\n'))
  assert.throws(() => inventory(files, owners, 'unknown'), /Unknown package source/)
  for (const [version, label] of [['5.4.5', 'Public domain'], ['5.8.1', '0BSD']]) {
    const lib = 'liblzma.so.5'
    const packages = new Map([[lib, { ...gtk, pkg: 'liblzma5', version }]])
    assert.ok(inventory([lib], packages, 'debian').get('liblzma5')[0].includes(label))
  }
  assert.throws(() => inventory(['unknown.so'], owners, 'debian'), /unknown owner/)
  owners.set('libjbig.so.0', { pkg: 'libjbig0' })
  assert.throws(() => inventory(['libjbig.so.0'], owners, 'ubuntu'), /Unreviewed.*libjbig0/)
})

test('AppDir retains the TIFF loader, both WebKit processes and notices for GTK and GIO modules',
  { skip: process.platform !== 'linux' }, t => {
    const dir = mkdtempSync(join(tmpdir(), 'appdir-'))
    t.after(() => rmSync(dir, { recursive: true }))
    function put(file, content = file) {
      const path = join(dir, file)
      mkdirSync(dirname(path), { recursive: true })
      writeFileSync(path, content)
    }
    for (const license of ['LGPL-2', 'LGPL-2.1', 'LGPL-3', 'GPL-3']) put('share/common-licenses/' + license)
    const owners = new Map()
    function library(file, pkg) {
      put('usr/lib/' + file)
      put('share/doc/' + pkg + '/copyright')
      owners.set(file.split('/').at(-1), { ...gtk, pkg })
    }
    library('gtk-3.0/printbackends/libprintbackend-file.so', gtk.pkg)
    library('gio/modules/libdconfsettings.so', 'dconf-gsettings-backend')
    for (const name of ['libgiognomeproxy', 'libgiognutls', 'libgiolibproxy']) {
      library('gio/modules/' + name + '.so', 'glib-networking')
    }
    library('gdk-pixbuf/loaders/libpixbufloader-tiff.so', 'libgdk-pixbuf-2.0-0')
    library('webkit/WebKitNetworkProcess', 'libwebkit2gtk-4.1-0')
    library('webkit/WebKitWebProcess', 'libwebkit2gtk-4.1-0')
    put('share/doc/' + gtk.pkg + '/copyright', 'See /usr/share/common-licenses/MPL-2.0. Also /usr/share/common-licenses/GPL')
    put('share/common-licenses/MPL-2.0', 'full text')
    symlinkSync('GPL-3', join(dir, 'share/common-licenses/GPL'))
    put('usr/lib/libjbig.so.0')
    put('usr/lib/libtiff.so.6')
    put('usr/share/doc/libjbig0/copyright')
    symlinkSync('libtiff.so.6', join(dir, 'usr/lib/libtiff.so'))
    put('usr/lib/App/' + notices, 'Rust packages\n')
    prepareAppDir(dir, 'App', () => owners, join(dir, 'share'))
    const text = readFileSync(join(dir, 'usr/lib/App', notices), 'utf8')
    assert.match(text, /^Rust packages/)
    assert.equal(readFileSync(join(dir, 'usr/share/common-licenses/MPL-2.0'), 'utf8'), 'full text')
    assert.equal(readFileSync(join(dir, 'usr/share/common-licenses/GPL'), 'utf8'), 'share/common-licenses/GPL-3')
    assert.match(text, /MPL-2.0\nfull text/)
    for (const [file, { pkg }] of owners) {
      assert.ok(text.includes(file))
      assert.ok(existsSync(join(dir, 'usr/share/doc', pkg, 'copyright')))
    }
    for (const file of ['lib/libjbig.so.0', 'lib/libtiff.so.6', 'share/doc/libjbig0']) {
      assert.ok(!existsSync(join(dir, 'usr', file)))
    }
    assert.ok(existsSync(join(dir, 'usr/lib/gdk-pixbuf/loaders/libpixbufloader-tiff.so')))
  })

// Exercise the real ownership query and final filesystem on Linux builders.
// A tiny launcher stands in for the runtime and reports the same byte offset.
test('the repacked filesystem contains the notices and preserves the runtime', {
  skip: process.platform !== 'linux' || !existsSync('/usr/bin/mksquashfs') ||
    !existsSync('/usr/bin/dpkg-query') || !existsSync('/usr/share/doc/libzstd1/copyright'),
}, t => {
  const dir = mkdtempSync(join(tmpdir(), 'image-'))
  t.after(() => rmSync(dir, { recursive: true }))
  const lib = join(dir, 'App.AppDir/usr/lib')
  mkdirSync(join(lib, 'App'), { recursive: true })
  writeFileSync(join(lib, 'App', notices), 'Bundled software\n')
  writeFileSync(join(lib, 'libzstd.so.1'), 'fixture')
  const image = join(dir, 'App.AppImage')
  const runtime = '#!/bin/sh\necho 64\nexit 0\n'.padEnd(64)
  writeFileSync(image, runtime + 'bad!', { mode: 0o755 })
  assert.throws(() => finishAppImage(dir, 'App'), /SquashFS header/)
  writeFileSync(image, runtime + 'hsqs')
  assert.equal(finishAppImage(dir, 'App'), image)
  assert.equal(readFileSync(image).subarray(0, 64).toString(), runtime)
  const text = execFileSync('unsquashfs', ['-cat', '-offset', '64', image, 'usr/lib/App/' + notices], { encoding: 'utf8' })
  assert.match(text, /libzstd1 .* — BSD or GPL-2 — Source: https:/)
  assert.match(text, /GNU LESSER GENERAL PUBLIC LICENSE/)
})
