package com.dick.core

import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.random.Random

/** 战斗公式求值（从 MechanicsEngine.kt 拆出，见 tools/ 的拆分记录）。
 *  白名单递归下降：变量 + 四则 + 括号 + max/min/floor/ceil/abs/random/randint
 */

/** 战斗公式求值（白名单递归下降：变量 + 四则 + 括号 + max<seiki>‌​‌​‌​‍‌‌​​‎‌​‍‎‌‌‎‎‌​​‎‌​‎‎‌​‌​‌​‌‌‌‌‍​‌‌‎‎‌‌​‎‌​‍‌‌​‌‎‌‌‎‎​‎‌‎‌‍‌‍​‎​‎‌‍​‌​‎‍‌‌‍​‎​‎​‍‌‍‌‌/min/floor/ceil/abs/random/randint） */
object BattleFormula {
    private val LABELS = listOf(
        "我方攻击" to "player_atk", "玩家攻击" to "player_atk",
        "我方防御" to "player_def", "玩家防御" to "player_def",
        "敌方攻击" to "atk", "对方攻击" to "atk",
        "敌方防御" to "def", "对方防御" to "def",
        "好感度" to "affection", "攻击力" to "player_atk", "防御力" to "player_def",
        "暴击率" to "crit", "最大值" to "max", "最小值" to "min",
        "四舍五入" to "round", "绝对值" to "abs",
        "攻击" to "player_atk", "防御" to "player_def",
        "速度" to "spd", "灵力" to "mp", "法力" to "mp", "生命" to "hp", "血量" to "hp",
        "好感" to "affection", "体力" to "stamina", "精力" to "stamina",
        "理智" to "san", "魅力" to "charm", "暴击" to "crit", "等级" to "level", "回合" to "turn",
        "取大" to "max", "取小" to "min", "取整" to "floor", "保底" to "clamp", "限制" to "clamp",
        "速" to "spd", "灵" to "mp", "血" to "hp",
    )

    private val PERCENT_RE = Regex("(\\d+(?:\\.\\d+)?)%")

    fun normalizeFoolproof(expr: String): String {
        var norm = expr
            .replace('＋', '+')
            .replace('－', '-')
            .replace('×', '*')
            .replace('÷', '/')
            .replace('（', '(')
            .replace('）', ')')
            .replace('，', ',')
        for ((zh, ident) in LABELS) {
            norm = norm.replace(zh, ident)
        }
        norm = PERCENT_RE.replace(norm) { m -> "(${m.groupValues[1]}*0.01)" }
        return norm.replace(Regex("\\bdef\\b"), "_def_")
    }

    fun eval(expr: String, vars: Map<String, Double>): Double {
        if (expr.isBlank()) throw IllegalArgumentException("公式不能为空，例如：攻击 × 1.5 - 敌方防御")
        val p = Parser(normalizeFoolproof(expr), vars)
        val v = p.parseExpr()
        p.expectEnd()
        return v
    }

    private class Parser(private val s: String, private val vars: Map<String, Double>) {
        private var pos = 0
        fun expectEnd() {
            skipWs()
            if (pos < s.length) throw IllegalArgumentException("公式多余字符 @$pos")
        }
        private fun skipWs() {
            while (pos < s.length && s[pos].isWhitespace()) pos++
        }
        private fun peek(): Char? = if (pos < s.length) s[pos] else null
        fun parseExpr(): Double {
            var v = parseTerm()
            while (true) {
                skipWs()
                when (peek()) {
                    '+' -> { pos++; v += parseTerm() }
                    '-' -> { pos++; v -= parseTerm() }
                    else -> return v
                }
            }
        }
        private fun parseTerm(): Double {
            var v = parseFactor()
            while (true) {
                skipWs()
                when (peek()) {
                    '*' -> { pos++; v *= parseFactor() }
                    '/' -> { pos++; v /= parseFactor() }
                    '%' -> { pos++; v %= parseFactor() }
                    else -> return v
                }
            }
        }
        private fun parseFactor(): Double {
            skipWs()
            val c = peek() ?: throw IllegalArgumentException("公式意外结束")
            if (c == '(') {
                pos++
                val v = parseExpr()
                skipWs()
                if (peek() != ')') throw IllegalArgumentException("缺少右括号")
                pos++
                return v
            }
            if (c == '-') { pos++; return -parseFactor() }
            if (c == '+') { pos++; return parseFactor() }
            if (c in '0'..'9') {
                val start = pos
                while (pos < s.length && (s[pos].isDigit() || s[pos] == '.')) pos++
                return s.substring(start, pos).toDoubleOrNull() ?: throw IllegalArgumentException("非法数字")
            }
            if (c.isLetter() || c == '_') {
                val start = pos
                while (pos < s.length && (s[pos].isLetterOrDigit() || s[pos] == '_')) pos++
                val name = s.substring(start, pos)
                skipWs()
                if (peek() == '(') {
                    pos++
                    val args = mutableListOf<Double>()
                    skipWs()
                    if (peek() != ')') {
                        while (true) {
                            args.add(parseExpr())
                            skipWs()
                            when (peek()) {
                                ',' -> { pos++; skipWs() }
                                ')' -> break
                                else -> throw IllegalArgumentException("函数参数错误")
                            }
                        }
                    }
                    if (peek() != ')') throw IllegalArgumentException("缺少右括号")
                    pos++
                    return when (name) {
                        "max" -> args.maxOrNull() ?: 0.0
                        "min" -> args.minOrNull() ?: 0.0
                        "abs" -> abs(args.firstOrNull() ?: 0.0)
                        "floor" -> floor(args.firstOrNull() ?: 0.0)
                        "ceil" -> ceil(args.firstOrNull() ?: 0.0)
                        "round" -> Math.round(args.firstOrNull() ?: 0.0).toDouble()
                        "clamp" -> if (args.size >= 3) args[0].coerceIn(args[1], args[2]) else (args.firstOrNull() ?: 0.0)
                        "random" -> Random.nextDouble()
                        "randint" -> if (args.size >= 2) Random.nextInt(args[0].toInt(), args[1].toInt() + 1).toDouble() else 0.0
                        else -> throw IllegalArgumentException("未知函数: $name")
                    }
                }
                val key = if (name == "_def_") "def" else name
                return vars[key] ?: throw IllegalArgumentException("未知变量: $name")
            }
            throw IllegalArgumentException("公式非法字符: $c")
        }
    }
}
