fn program_file(p: load.Project, env: names.Env, fakes: List<String>, name: String, files: Files, templates: Files) -> Bytes | BuildError
  match lower.lower_program(p, env, checking.resource_names(p, "resources"), fakes, true, helper_names(), files)
    lower.CannotLower e => return BuildError(message: e.text)
    lower.Lowered l =>
      if l.program.ones > image.max_ones()
        return BuildError(message: "za dużo wariantów bez pól")
      match image.read_template(templates, ".", image.kind_of(resource_types(p)))
        FileError => return BuildError(message: "nie da się przeczytać szablonu programu")
        image.Template t => return try finished(t, l.program, name)

fn finished(t: image.Template, l: Program, name: String) -> Bytes | BuildError
  code = machine.assemble(tidy.tidy_funcs(l.funcs), helpers())
  bases = machine.Bases(code: t.code, data: image.data_base(t, len(code.words)), ones: t.ones, helpers: t.helpers)
  match machine.link(code, bases)
    machine.LinkError e => return BuildError(message: e.message)
    List words =>
      match image.linked(t, words, image.placed(l.data, l.places, code.starts), name)
        image.BadImage bad => return BuildError(message: bad.message)
        Bytes b => return b

// Typy zasobów programu z sowa.toml.
fn resource_types(p: load.Project) -> List<String>
  var out = []
  for e in load.section(p.toml, "resources")
    match e.value
      load.TomlTable t =>
        for f in t.fields
          match f.value
            load.TomlText x =>
              if f.name == "type"
                out = out + [x.text]
            _ => _ = f
      _ => _ = e
  return out

fn helper_names() -> List<String>
  return split(join([
    "free err_int err_mul err_fin err_rem err_div err_at alloc rec_copy str_inc dyn_inc tv_ fv_ conv same",
    "s_eq s_cmp s_cat s_add s_all s_one s_int s_len s_trim s_parse s_char s_has s_starts s_split s_first",
    "s_piece s_chars s_swap s_join l_new l_room l_push l_cat l_rev l_set bytes_set l_has l_distinct l_same l_sort",
    "v_add v_sub v_mul v_div v_rem v_neg v_eq v_cmp v_bool v_iter v_widen v_str v_is v_named v_len v_idx",
    "conform_ v_as v_strict ty_new v_single v_dec v_mk v_with v_field v_take v_call v_nomatch v_orblock",
    "v_fn v_apply v_html map_get_ map_take_ map_ftake map_has_ i_op byte write_ random choice lines",
    "lines_bad lines_next chunks_next b_segments_ b_parse_int_ b_parse_money_ b_parse_float_ b_parse_date_",
    "b_to_string_ b_to_json_ b_to_float_ b_to_money_ b_round_ b_floor_ b_abs_ b_sqrt_ b_sum_ b_distinct_",
    "b_sort_by_ b_group_by_ b_len_ b_at_ b_replace_at_ b_join_ b_split_ b_chars_ b_char_ b_trim_ b_lower_ b_upper_",
    "b_remove_ b_drop_prefix_ b_pad_left_ b_starts_with_ b_contains_ b_matches_ b_only_digits_",
    "b_nip_checksum_ok_ b_valid_email_ b_put_ b_drop_key_ b_keys_ b_values_ b_bytes_ b_to_bytes_",
    "b_to_text_ b_to_hex_ b_bit_and_ b_bit_or_ b_bit_xor_ b_shift_left_ b_shift_right_ b_empty_map_",
  ], " "), " ")

fn helpers() -> machine.Helpers
  return machine.Helpers(free: 0, err_int: 1, err_mul: 2, err_fin: 3, err_rem: 4, err_div: 5, err_at: 6)
