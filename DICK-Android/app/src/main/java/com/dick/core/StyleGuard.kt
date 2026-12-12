package com.dick.core

/**
 * StyleGuard —— 非管控式神经心理学表达调节器（与桌面版 Rust `dick-rp::style_guard` 对齐）。
 *
 * 默认不对生成文本做任何事后强制替换或删改（`legacyRewrite = false`），
 * 而是通过边缘唤醒度（Arousal）、工作记忆负荷（WM Load）与语义习惯化（Habituation）
 * 生成非命令式的内生认知线索，让角色表达自然贴近人类心理动态。
 */
object StyleGuard {
    const val GRAMMAR_OFFSET = 0.10
    const val ENABLED = true

    data class NeuroState(
        val arousal: Float,
        val wmLoad: Float,
        val habituatedPatterns: List<String>,
    ) {
        fun innerCue(): String {
            val cues = mutableListOf<String>()
            if (arousal >= 0.65f) {
                cues.add("当前情绪唤醒度偏高：前额叶对修辞的刻意修饰会自然放松，反应更直接、带一点停顿或感官细节，不必把每句话都说得工整。")
            } else if (arousal <= 0.25f) {
                cues.add("当前处于低唤醒/默认模式状态：思绪可以自然游走，允许出现随口一提的联想、半句留白或生活化的走神。")
            }
            if (wmLoad >= 0.70f) {
                cues.add("工作记忆负荷较重：人类一次通常只抓得住眼下最在意的一两个点，不必面面俱到地逐条回应。")
            }
            if (habituatedPatterns.isNotEmpty()) {
                return buildString {
                    append("【神经状态与习惯化感知】\n")
                    if (cues.isNotEmpty()) append(cues.joinToString("\n")).append("\n")
                    append("近期重复出现过的表达（「")
                    append(habituatedPatterns.joinToString(" / "))
                    append("」）已产生语义习惯化，表达重心可自然转向别的感官或动作。")
                }
            }
            if (cues.isEmpty()) return ""
            return "【神经状态感知】\n" + cues.joinToString("\n")
        }
    }

    fun analyzeNeuroState(recentAssistantTurns: List<String>, lastUserText: String): NeuroState {
        val arousal = estimateArousal(lastUserText)
        val totalChars = recentAssistantTurns.takeLast(4).sumOf { it.length } + lastUserText.length
        val wmLoad = (totalChars / 900f).coerceIn(0.1f, 1.0f)
        val habituated = detectRepeatedCliches(recentAssistantTurns.takeLast(4), minTurns = 2)
        return NeuroState(arousal, wmLoad, habituated)
    }

    private fun estimateArousal(text: String): Float {
        if (text.isBlank()) return 0.35f
        var score = 0.30f
        score += (text.count { it == '！' || it == '!' }) * 0.15f
        score += (text.count { it == '？' || it == '?' }) * 0.08f
        val cues = listOf("快", "别", "救", "痛", "怕", "哭", "怒", "讨厌", "喜欢", "心跳", "紧张", "急")
        for (kw in cues) {
            if (text.contains(kw)) score += 0.12f
        }
        return score.coerceIn(0f, 1f)
    }

    fun detectRepeatedCliches(turns: List<String>, minTurns: Int = 2): List<String> {
        val counts = HashMap<String, Int>()
        val punc = setOf('，', '。', '！', '？', '、', '；', '：', '“', '”', '「', '」')
        for (turn in turns) {
            val clean = turn.filter { !it.isWhitespace() && it !in punc }
            if (clean.length < 5) continue
            val seen = HashSet<String>()
            for (i in 0..clean.length - 5) {
                val gram = clean.substring(i, i + 5)
                if (seen.add(gram)) {
                    counts[gram] = (counts[gram] ?: 0) + 1
                }
            }
        }
        return counts.entries
            .filter { it.value >= minTurns.coerceAtLeast(2) }
            .sortedWith(compareByDescending<Map.Entry<String, Int>> { it.value }.thenBy { it.key })
            .take(4)
            .map { it.key }
    }

    /** 非管控式透传：保留角色原始表达，不再事后强制洗稿。 */
    @Suppress("UNUSED_PARAMETER")
    fun guard(
        text: String,
        enabled: Boolean = ENABLED,
        longSentence: Boolean = false,
        legacyRewrite: Boolean = false,
    ): String {
        if (!enabled || !legacyRewrite) return text
        return text.trim()
    }
}
