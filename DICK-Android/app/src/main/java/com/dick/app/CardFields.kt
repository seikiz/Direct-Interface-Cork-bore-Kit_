// 生成物：由 dick-cli gen 从 design/card_fields.json 生成，别手改。
package com.dick.app

data class CardSection(val id: String, val mode: String, val keys: List<String>)

object CardFields {
    const val VERSION = 1
    const val COLLAPSE_LINES = 8
    const val KV_VALUE_CHARS = 120
    const val MAX_TEXT_CHARS = 4000
    val TITLE_KEYS: List<String> = listOf("name", "char_name", "character_name", "title")
    val SECTIONS: List<CardSection> = listOf(
        CardSection("setting", "body", listOf("system_prompt", "prompt", "description", "background", "scenario", "setting", "world_setting", "context")),
        CardSection("persona", "body", listOf("personality", "性格", "个性", "appearance", "外貌", "外表", "speech", "speech_style", "语气")),
        CardSection("greeting", "body", listOf("greeting", "first_mes", "opening", "first_message", "initial_scene", "alternate_greetings")),
        CardSection("profile", "kv", listOf("age", "gender", "occupation", "race", "species", "height", "birthday", "author", "version", "tags", "created_at", "time_period")),
        CardSection("era", "kv", listOf("params.era", "params.era_kind", "params.space", "params.region", "era", "era_kind", "space", "region")),
        CardSection("rules", "list", listOf("rules", "narrative_tips", "factions", "geography", "example_dialogues")),
    )
    val OTHER: CardSection = CardSection("other", "kv", emptyList())
    val FIELD_LABEL_KEYS: Map<String, String> = mapOf(
        "age" to "card_f_age",
        "appearance" to "card_f_appearance",
        "author" to "card_f_author",
        "background" to "card_f_background",
        "birthday" to "card_f_birthday",
        "created_at" to "card_f_created_at",
        "description" to "card_f_system_prompt",
        "era" to "card_f_era",
        "era_kind" to "card_f_era_kind",
        "gender" to "card_f_gender",
        "height" to "card_f_height",
        "mes_example" to "card_f_mes_example",
        "notes" to "card_f_notes",
        "occupation" to "card_f_occupation",
        "params.era" to "card_f_era",
        "params.era_kind" to "card_f_era_kind",
        "params.region" to "card_f_region",
        "params.space" to "card_f_space",
        "personality" to "card_f_personality",
        "prompt" to "card_f_system_prompt",
        "race" to "card_f_race",
        "region" to "card_f_region",
        "scenario" to "card_f_background",
        "space" to "card_f_space",
        "species" to "card_f_race",
        "speech" to "card_f_speech",
        "speech_style" to "card_f_speech",
        "system_prompt" to "card_f_system_prompt",
        "tags" to "card_f_tags",
        "time_period" to "card_f_time_period",
        "version" to "card_f_version",
        "个性" to "card_f_personality",
        "外表" to "card_f_appearance",
        "外貌" to "card_f_appearance",
        "性格" to "card_f_personality",
        "语气" to "card_f_speech",
    )
    val HIDDEN_KEYS: Set<String> = setOf("card_data", "history_tree", "extensions", "world_entries")
    val HIDDEN_PREFIXES: List<String> = listOf("_")
    fun sectionLabel(id: String): String = when (id) {
        "setting" -> I18n.t("card_sec_setting", "角色设定")
        "persona" -> I18n.t("card_sec_persona", "性格 / 外貌")
        "greeting" -> I18n.t("card_sec_greeting", "开场白")
        "profile" -> I18n.t("card_sec_profile", "基本信息")
        "era" -> I18n.t("card_sec_era", "年代 / 空间")
        "rules" -> I18n.t("card_sec_rules", "规则")
        "other" -> I18n.t("card_sec_other", "其它信息")
        else -> ""
    }
    fun fieldLabel(key: String): String = when (key) {
        "age" -> I18n.t("card_f_age", "年龄")
        "appearance" -> I18n.t("card_f_appearance", "外貌")
        "author" -> I18n.t("card_f_author", "作者")
        "background" -> I18n.t("card_f_background", "背景")
        "birthday" -> I18n.t("card_f_birthday", "生日")
        "created_at" -> I18n.t("card_f_created_at", "创建时间")
        "description" -> I18n.t("card_f_system_prompt", "设定正文")
        "era" -> I18n.t("card_f_era", "年代")
        "era_kind" -> I18n.t("card_f_era_kind", "年代类型")
        "gender" -> I18n.t("card_f_gender", "性别")
        "height" -> I18n.t("card_f_height", "身高")
        "mes_example" -> I18n.t("card_f_mes_example", "对话示例")
        "notes" -> I18n.t("card_f_notes", "备注")
        "occupation" -> I18n.t("card_f_occupation", "职业")
        "params.era" -> I18n.t("card_f_era", "年代")
        "params.era_kind" -> I18n.t("card_f_era_kind", "年代类型")
        "params.region" -> I18n.t("card_f_region", "地区")
        "params.space" -> I18n.t("card_f_space", "空间")
        "personality" -> I18n.t("card_f_personality", "性格")
        "prompt" -> I18n.t("card_f_system_prompt", "设定正文")
        "race" -> I18n.t("card_f_race", "种族")
        "region" -> I18n.t("card_f_region", "地区")
        "scenario" -> I18n.t("card_f_background", "背景")
        "space" -> I18n.t("card_f_space", "空间")
        "species" -> I18n.t("card_f_race", "种族")
        "speech" -> I18n.t("card_f_speech", "说话风格")
        "speech_style" -> I18n.t("card_f_speech", "说话风格")
        "system_prompt" -> I18n.t("card_f_system_prompt", "设定正文")
        "tags" -> I18n.t("card_f_tags", "标签")
        "time_period" -> I18n.t("card_f_time_period", "时间")
        "version" -> I18n.t("card_f_version", "版本")
        "个性" -> I18n.t("card_f_personality", "性格")
        "外表" -> I18n.t("card_f_appearance", "外貌")
        "外貌" -> I18n.t("card_f_appearance", "外貌")
        "性格" -> I18n.t("card_f_personality", "性格")
        "语气" -> I18n.t("card_f_speech", "说话风格")
        else -> ""
    }
}
