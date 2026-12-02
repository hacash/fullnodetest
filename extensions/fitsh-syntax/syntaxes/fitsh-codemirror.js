// Fitsh language mode for CodeMirror 5
(function(mod) {
  if (typeof exports == "object" && typeof module == "object")
    mod(require("codemirror"));
  else if (typeof define == "function" && define.amd)
    define(["codemirror"], mod);
  else
    mod(CodeMirror);
})(function(CodeMirror) {
"use strict";

CodeMirror.defineMode("fitsh", function(conf, parserConf) {
  var operators = /->|::|\+\+|\+=|-=|\*=|/=|==|!=|<=|>=|&&|\|\*\*|<<|>>|\||&|\^|[+\-*/%!<>]/;
  var delimiters = /:|\.|\{|\}|\(|\)|\[|\]/;
  var keywords = /contract|library|inherit|abstract|function|deploy|public|private|virtual|param|lib|callcode|callview|callpure|callthis|callself|callsuper|call|bytecode|ircode|bind|const|var|let/;
  var controlKeywords = /if|else|while|return|abort|throw|assert|print|log|end/;
  var logicalKeywords = /and|or|not|as|is/;
  var types = /nil|bool|bytes|address|list|map|struct|tuple|u8|u16|u32|u64|u128|u256|uint|true|false/;
  var builtinFunctions = /protocol_cost|nonce|construct_argv|storage_(?:save|load|del|rest|rent)|memory_(?:put|get)|global_(?:put|get)|heap_(?:grow|write|read|read_uint|read_uint_long|write_x|write_xl|slice)|buf_(?:cut|left|right|left_drop|right_drop)|byte|size|new_list|new_map|append|insert|remove|clear|merge|length|haskey|item_get|keys|values|head|back|clone|unpack_list|context_address|hac_to_mei|hac_to_zhu|mei_to_hac|zhu_to_hac|address_ptr|sha2|sha3|ripemd160|transfer_hac(?:d)?(?:_single)?_?(?:to|from|from_to)|transfer_sat(?:_from_to)?|transfer_asset(?:_from_to)?|block_height|tx_main_address|balance|check_signature/;
  var directives = /pragma|progma|use/;
  var slotReference = /\$[0-9]{1,3}/;
  var stringPrefixes = ['"', "'"];

  var startState = function() {
    return { next: "base" };
  };

  var base = function(stream, state) {
    if (stream.eatSpace()) return null;
    var ch = stream.peek();

    // Line comment
    if (ch == "/" && stream.match("//")) {
      stream.skipToEnd();
      return "comment";
    }

    // Block comment
    if (ch == "/" && stream.match("/*")) {
      state.next = "block";
      return "comment";
    }

    // String literal
    if (stringPrefixes.indexOf(ch) !== -1) {
      state.next = "string";
      stream.next();
      return "string";
    }

    // Hex number
    if (stream.match(/0x[0-9a-fA-F_]+/)) return "number";
    // Binary number
    if (stream.match(/0b[01_]+/)) return "number";
    // Decimal number
    if (stream.match(/[0-9][0-9_]*/)) return "number";

    // Slot reference
    if (stream.match(slotReference)) return "variable";

    // Operators
    if (stream.match(operators)) return "operator";

    // Delimiters
    if (stream.match(delimiters)) return null;

    // Built-in functions
    if (stream.match(builtinFunctions)) return "builtin";

    // Keywords
    if (stream.match(keywords)) return "keyword";
    if (stream.match(controlKeywords)) return "keyword";
    if (stream.match(logicalKeywords)) return "keyword";
    if (stream.match(types)) return "type";
    if (stream.match(directives)) return "def";

    // Identifiers
    if (stream.match(/[_$a-zA-Z][_$a-zA-Z0-9]*/)) return "variable";

    stream.next();
    return null;
  };

  var string = function(stream, state) {
    var ch;
    while ((ch = stream.peek()) != null) {
      if (ch == "\\") {
        stream.next();
        stream.next();
        continue;
      }
      if (ch == stream.string[stream.start]) {
        stream.next();
        state.next = "base";
        return "string";
      }
      stream.next();
    }
    state.next = "base";
    return "string";
  };

  var block = function(stream, state) {
    var ch;
    while ((ch = stream.peek()) != null) {
      if (ch == "*" && stream.match("*/")) {
        state.next = "base";
        return "comment";
      }
      stream.next();
    }
    state.next = "base";
    return "comment";
  };

  return {
    startState: startState,
    copyState: function(s) { return { next: s.next }; },
    token: function(stream, state) {
      return (state.next || base)(stream, state);
    },
    indent: function() { return 0; },
    blockCommentStart: "/*",
    blockCommentEnd: "*/",
    lineCommentStart: "//"
  };
});

CodeMirror.defineMIME("text/x-fitsh", "fitsh");
});
