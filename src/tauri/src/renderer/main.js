// Copyright 2026 Contextual, Inc. https://agentrq.com
// This notice may not be modified or removed.
// SPDX-License-Identifier: AGPL-3.0-only OR LicenseRef-AgentRQ-Commercial

// The bridge first: desktop's renderer reads window.agentrq as it loads.
import '../bridge/index.js'
import './panel-guest.js'
import '../../../agentrq/desktop/src/renderer/main.js'
