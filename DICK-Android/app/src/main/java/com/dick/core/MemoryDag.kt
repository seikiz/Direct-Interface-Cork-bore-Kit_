package com.dick.core

import java.util.ArrayDeque

/**
 * 无环记忆有向图（MemoryDag）+ 多维倒排索引（MemoryIndex），与桌面版 Rust `dick-tree::dag` 对齐。
 *
 * 防止逻辑崩坏：
 * 1. 插入边前做可达性检查，数学上杜绝成环；
 * 2. `SUPERSEDES` 边标记旧事实失效，索引召回与因果闭包自动剔除被覆盖节点；
 * 3. Bigram 倒排索引支持快速相关性检索与群聊物理隔离。
 */
class MemoryDag {
    enum class EdgeKind { PARENT, CAUSAL, SUPPORTS, SUPERSEDES, MERGED_FROM }

    data class DagNode(
        val id: String,
        val role: String,
        val content: String,
        val speaker: String? = null,
        val pinned: Boolean = false,
        val visibleTo: Set<String>? = null,
        val privateTo: String? = null,
    )

    data class DagEdge(val from: String, val to: String, val kind: EdgeKind)

    private val nodes = LinkedHashMap<String, DagNode>()
    private val edges = mutableListOf<DagEdge>()
    private val bigrams = HashMap<String, MutableSet<String>>()
    private val superseded = HashSet<String>()

    fun upsertNode(node: DagNode) {
        removeFromIndex(node.id)
        nodes[node.id] = node
        val clean = node.content.filter { !it.isWhitespace() }
        for (i in 0 until (clean.length - 1)) {
            val bg = clean.substring(i, i + 2)
            bigrams.getOrPut(bg) { HashSet() }.add(node.id)
        }
    }

    private fun removeFromIndex(id: String) {
        for (set in bigrams.values) set.remove(id)
    }

    fun addEdge(from: String, to: String, kind: EdgeKind): Boolean {
        if (from !in nodes || to !in nodes) return false
        if (from == to || canReach(to, from)) return false
        val edge = DagEdge(from, to, kind)
        if (edge !in edges) edges.add(edge)
        if (kind == EdgeKind.SUPERSEDES) superseded.add(to)
        return true
    }

    private fun canReach(start: String, target: String): Boolean {
        val visited = HashSet<String>()
        val q = ArrayDeque<String>()
        q.add(start)
        while (q.isNotEmpty()) {
            val cur = q.removeFirst()
            if (cur == target) return true
            if (!visited.add(cur)) continue
            for (e in edges) {
                if (e.from == cur && e.to !in visited) q.add(e.to)
            }
        }
        return false
    }

    fun isSuperseded(id: String): Boolean = id in superseded

    fun querySalient(
        query: String,
        roleName: String? = null,
        excludeIds: Set<String> = emptySet(),
        topK: Int = 3,
    ): List<DagNode> {
        val clean = query.filter { !it.isWhitespace() }
        if (clean.length < 2 || topK <= 0) return emptyList()
        val hits = HashMap<String, Int>()
        for (i in 0 until (clean.length - 1)) {
            val bg = clean.substring(i, i + 2)
            bigrams[bg]?.forEach { id ->
                if (id !in superseded && id !in excludeIds) {
                    hits[id] = (hits[id] ?: 0) + 1
                }
            }
        }
        return hits.entries
            .mapNotNull { (id, h) ->
                val n = nodes[id] ?: return@mapNotNull null
                if (n.role == "system" || n.content.isBlank()) return@mapNotNull null
                if (roleName != null) {
                    if (n.visibleTo != null && roleName !in n.visibleTo) return@mapNotNull null
                    if (n.privateTo != null && n.privateTo != roleName) return@mapNotNull null
                }
                val score = h + if (n.pinned) 3 else 0
                n to score
            }
            .sortedByDescending { it.second }
            .take(topK)
            .map { it.first }
    }
}
