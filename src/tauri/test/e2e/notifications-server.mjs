// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

import { createServer } from 'node:http'

function readBody(request) {
  return new Promise((resolve) => {
    let body = ''
    request.on('data', (chunk) => (body += chunk))
    request.on('end', () => resolve(body))
  })
}


const server = createServer(async (request, response) => {
  const url = new URL(request.url, 'http://127.0.0.1')
  const route = `${request.method} ${url.pathname}`

  if (route !== 'POST /api/v1/__acceptance') {
    response.writeHead(404).end()
    return
  }
  const body = await readBody(request)
  response.writeHead(204).end()
  console.log(body)
  const { step } = JSON.parse(body)
  if (step === 'done' || step === 'failed') {
    server.close(() => process.exit(step === 'done' ? 0 : 1))
  }
})
server.listen(Number(process.argv[2]), '127.0.0.1')
