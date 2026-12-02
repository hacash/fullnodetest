(function(global) {
    function registerFitshPrismLanguage() {
        if (typeof Prism === 'undefined') {
            return false;
        }

        Prism.languages.fitsh = {
            comment: /\/\/.*|\/\*[\s\S]*?\*\//,
            string: {
                pattern: /(["'])(?:\\(?:\r\n|[\s\S])|(?!\1)[^\r\n\\])*\1/,
                greedy: true
            },
            number: /\b0x[0-9A-Fa-f_]+\b|\b0b[01_]+\b|\b[0-9][0-9_]*\b/,
            directive: /\b(?:pragma|use)\b/,
            // New-track test DSL orchestration hooks `test.<hook>( … )` — the
            // 20-hook selector table in fitshc/src/testrt.rs (HookSigns).
            // Listed before `keyword` so `test.view(` wins over the `view`
            // function modifier.
            'test-hook': /\btest\.(?:new_tx|deploy|advance|by|signers|gas|message|blob|set_hac|set_sat|set_asset|set_diamonds|set_storage|balance_hac|balance_sat|balance_fungible|balance_diamonds|view|height|log)\b(?=\s*\()/,
            // New-track main-call submit `main.<fn>( … )` (the run submit slot).
            'main-submit': /\bmain\.[A-Za-z_][A-Za-z0-9_]*(?=\s*\()/,
            // New-track debug-section prelude statements (fitshc/src/testdsl.rs):
            // `account`, `deploy`, `advance`, `balance <who> hac|sat|asset|diamond = ..`,
            // `storage <name> <key> = <value>`. The negative lookahead keeps the
            // `balance()` contract native on the system-fn rule.
            prelude: /\b(?:account|advance|balance|storage)\b(?!\s*\()/,
            'prelude-kind': /\bbalance\s+[A-Za-z_][A-Za-z0-9_]*\s+(?:hac|sat|asset|diamond)\b/,
            keyword: /\b(?:contract|library|inherit|abstract|external|inner|edit|view|pure|virtual|function|deploy|param|lib|ext|upper|call|callext|callextview|calluseview|callusepure|callthis|callself|callsuper|callselfview|callselfpure|codecall|bytecode|ircode|debug|release|bind|const|var|let|if|else|while|break|continue|return|abort|require|throw|assert|print|log|end|and|or|not|as|is|this|self|super)\b/,
            'type-name': [
                {
                    pattern: /(\b(?:contract|library|inherit)\s+)[A-Za-z_][A-Za-z0-9_]*/,
                    lookbehind: true,
                    alias: 'type'
                },
                {
                    pattern: /(->\s*)[A-Za-z_][A-Za-z0-9_]*/,
                    lookbehind: true,
                    alias: 'type'
                },
                {
                    pattern: /(\bas\s+)[A-Za-z_][A-Za-z0-9_]*/,
                    lookbehind: true,
                    alias: 'type'
                }
            ],
            type: /\b(?:nil|bool|bytes|address|list|map|struct|tuple|u8|u16|u32|u64|u128|true|false)\b/,
            'system-var': /\b(?:protocol_cost|nonce|construct_argv)\b/,
            'extension-fn': [
                /\b[A-Za-z_][A-Za-z0-9_]*\.[A-Za-z_][A-Za-z0-9_]*(?=\s*\()/,
                /\b[A-Za-z_][A-Za-z0-9_]*::[A-Za-z_][A-Za-z0-9_]*\b/
            ],
            'system-fn': /\b(?:storage_(?:save|load|del|rest|rent)|memory_(?:put|get|take)|intent_(?:new|use|pop|put|get|take)|intent_current|global_(?:put|get)|heap_(?:grow|write|read|read_uint|read_uint_long|write_x|write_xl|slice)|buf_(?:cut|left|right|left_drop|right_drop)|byte|size|new_list|new_map|append|insert|remove|clear|merge|length|haskey|item_get|keys|values|head|back|clone|unpack_list|context_address|hac_to_mei|hac_to_zhu|mei_to_hac|zhu_to_hac|u64_to_fold64|fold64_to_u64|pack_asset|address_ptr|sha2|sha3|ripemd160|transfer_hac(?:d)?(?:_single)?_?(?:to|from|from_to)|transfer_sat(?:_from_to)?|transfer_asset(?:_from_to)?|block_height|tx_main_addr|balance|check_signature)\b(?=\s*\()/,
            slot: /\$[0-9]{1,3}\b/,
            function: /\b[A-Za-z_][A-Za-z0-9_]*(?=\s*\()/,
            operator: /->|::|\+\+|\+=|-=|\*=|\/=|==|!=|<=|>=|&&|\|\||\*\*|<<|>>|\||&|\^|[+\-*\/%!<>]/,
            punctuation: /[{}()\[\],.:]/
        };
        return true;
    }

    global.__registerFitshPrismLanguage = registerFitshPrismLanguage;
    registerFitshPrismLanguage();
})(window);
