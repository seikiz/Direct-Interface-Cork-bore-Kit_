// 生成物：由 dick-cli gen 从 design/card_fields.json 生成，别手改。
window.DICK_CARD_FIELDS = {
  version: 1,
  collapseLines: 8,
  kvValueChars: 120,
  maxTextChars: 4000,
  titleKeys: ["name", "char_name", "character_name", "title"],
  sections: [
    { id: "setting", mode: "body", labelKey: "card_sec_setting", keys: ["system_prompt", "prompt", "description", "background", "scenario", "setting", "world_setting", "context"] },
    { id: "persona", mode: "body", labelKey: "card_sec_persona", keys: ["personality", "性格", "个性", "appearance", "外貌", "外表", "speech", "speech_style", "语气"] },
    { id: "greeting", mode: "body", labelKey: "card_sec_greeting", keys: ["greeting", "first_mes", "opening", "first_message", "initial_scene", "alternate_greetings"] },
    { id: "profile", mode: "kv", labelKey: "card_sec_profile", keys: ["age", "gender", "occupation", "race", "species", "height", "birthday", "author", "version", "tags", "created_at", "time_period"] },
    { id: "era", mode: "kv", labelKey: "card_sec_era", keys: ["params.era", "params.era_kind", "params.space", "params.region", "era", "era_kind", "space", "region"] },
    { id: "rules", mode: "list", labelKey: "card_sec_rules", keys: ["rules", "narrative_tips", "factions", "geography", "example_dialogues"] },
  ],
  other: { id: "other", mode: "kv", labelKey: "card_sec_other" },
  fieldLabels: {
    "age": "card_f_age",
    "appearance": "card_f_appearance",
    "author": "card_f_author",
    "background": "card_f_background",
    "birthday": "card_f_birthday",
    "created_at": "card_f_created_at",
    "description": "card_f_system_prompt",
    "era": "card_f_era",
    "era_kind": "card_f_era_kind",
    "gender": "card_f_gender",
    "height": "card_f_height",
    "mes_example": "card_f_mes_example",
    "notes": "card_f_notes",
    "occupation": "card_f_occupation",
    "params.era": "card_f_era",
    "params.era_kind": "card_f_era_kind",
    "params.region": "card_f_region",
    "params.space": "card_f_space",
    "personality": "card_f_personality",
    "prompt": "card_f_system_prompt",
    "race": "card_f_race",
    "region": "card_f_region",
    "scenario": "card_f_background",
    "space": "card_f_space",
    "species": "card_f_race",
    "speech": "card_f_speech",
    "speech_style": "card_f_speech",
    "system_prompt": "card_f_system_prompt",
    "tags": "card_f_tags",
    "time_period": "card_f_time_period",
    "version": "card_f_version",
    "个性": "card_f_personality",
    "外表": "card_f_appearance",
    "外貌": "card_f_appearance",
    "性格": "card_f_personality",
    "语气": "card_f_speech",
  },
  hiddenKeys: ["card_data", "history_tree", "extensions", "world_entries"],
  hiddenPrefixes: ["_"]
};

window.DICK_CARD_LABEL = function (id) {
  switch (id) {
    case "setting": return T.card_sec_setting || '';
    case "persona": return T.card_sec_persona || '';
    case "greeting": return T.card_sec_greeting || '';
    case "profile": return T.card_sec_profile || '';
    case "era": return T.card_sec_era || '';
    case "rules": return T.card_sec_rules || '';
    case "other": return T.card_sec_other || '';
    default: return '';
  }
};

window.DICK_CARD_FIELD_LABEL = function (key) {
  if (["age"].indexOf(key) >= 0) return T.card_f_age || '';
  if (["appearance", "外表", "外貌"].indexOf(key) >= 0) return T.card_f_appearance || '';
  if (["author"].indexOf(key) >= 0) return T.card_f_author || '';
  if (["background", "scenario"].indexOf(key) >= 0) return T.card_f_background || '';
  if (["birthday"].indexOf(key) >= 0) return T.card_f_birthday || '';
  if (["created_at"].indexOf(key) >= 0) return T.card_f_created_at || '';
  if (["era", "params.era"].indexOf(key) >= 0) return T.card_f_era || '';
  if (["era_kind", "params.era_kind"].indexOf(key) >= 0) return T.card_f_era_kind || '';
  if (["gender"].indexOf(key) >= 0) return T.card_f_gender || '';
  if (["height"].indexOf(key) >= 0) return T.card_f_height || '';
  if (["mes_example"].indexOf(key) >= 0) return T.card_f_mes_example || '';
  if (["notes"].indexOf(key) >= 0) return T.card_f_notes || '';
  if (["occupation"].indexOf(key) >= 0) return T.card_f_occupation || '';
  if (["personality", "个性", "性格"].indexOf(key) >= 0) return T.card_f_personality || '';
  if (["race", "species"].indexOf(key) >= 0) return T.card_f_race || '';
  if (["params.region", "region"].indexOf(key) >= 0) return T.card_f_region || '';
  if (["params.space", "space"].indexOf(key) >= 0) return T.card_f_space || '';
  if (["speech", "speech_style", "语气"].indexOf(key) >= 0) return T.card_f_speech || '';
  if (["description", "prompt", "system_prompt"].indexOf(key) >= 0) return T.card_f_system_prompt || '';
  if (["tags"].indexOf(key) >= 0) return T.card_f_tags || '';
  if (["time_period"].indexOf(key) >= 0) return T.card_f_time_period || '';
  if (["version"].indexOf(key) >= 0) return T.card_f_version || '';
  return '';
};
