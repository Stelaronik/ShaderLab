/*
 * Small bridge between Rust and CodeMirror 5.
 *
 * Rust only needs five operations: initialize, get, set, refresh and focus.
 * Keeping the CodeMirror-specific JavaScript here means the Rust code is not
 * coupled to the editor implementation.
 */
(function () {
    "use strict";

    var editor = null;
    var onChange = null;
    var silent = false;
    var resizeObserver = null;

    function words(value) {
        var result = {};
        value.split(/\s+/).forEach(function (word) {
            if (word) result[word] = true;
        });
        return result;
    }

    function registerWgslMode() {
        if (!window.CodeMirror || !window.CodeMirror.modes.clike) return;

        CodeMirror.defineMIME("text/x-wgsl", {
            name: "clike",
            keywords: words(
                "alias break case const const_assert continue continuing default " +
                "diagnostic discard else enable false for fn if let loop override " +
                "requires return struct switch true var while"
            ),
            types: words(
                "bool f16 f32 i32 u32 vec2 vec3 vec4 vec2f vec3f vec4f vec2h vec3h vec4h " +
                "vec2i vec3i vec4i vec2u vec3u vec4u mat2x2f mat2x3f mat2x4f mat3x2f " +
                "mat3x3f mat3x4f mat4x2f mat4x3f mat4x4f mat2x2 mat3x3 mat4x4 array " +
                "atomic ptr sampler sampler_comparison texture_1d texture_2d texture_2d_array " +
                "texture_3d texture_cube texture_cube_array texture_multisampled_2d " +
                "texture_storage_1d texture_storage_2d texture_storage_2d_array " +
                "texture_storage_3d texture_depth_2d texture_depth_2d_array " +
                "texture_depth_cube texture_depth_cube_array texture_depth_multisampled_2d"
            ),
            builtin: words(
                "abs acos acosh all any asin asinh atan atanh atan2 ceil clamp cos cosh " +
                "countLeadingZeros countOneBits countTrailingZeros cross degrees determinant " +
                "distance dot exp exp2 extractBits faceForward firstLeadingBit firstTrailingBit " +
                "floor fma fract frexp insertBits inverseSqrt ldexp length log log2 max min mix " +
                "modf normalize pow quantizeToF16 radians reflect refract reverseBits round " +
                "saturate sign sin sinh smoothstep sqrt step tan tanh transpose trunc " +
                "select arrayLength atomicLoad atomicStore atomicAdd atomicSub atomicMax " +
                "atomicMin atomicAnd atomicOr atomicXor atomicExchange atomicCompareExchangeWeak " +
                "dpdx dpdxCoarse dpdxFine dpdy dpdyCoarse dpdyFine fwidth fwidthCoarse fwidthFine " +
                "textureDimensions textureGather textureGatherCompare textureLoad textureNumLayers " +
                "textureNumLevels textureNumSamples textureSample textureSampleBias " +
                "textureSampleCompare textureSampleCompareLevel textureSampleGrad " +
                "textureSampleLevel textureSampleBaseClampToEdge textureStore pack4x8snorm " +
                "pack4x8unorm pack2x16snorm pack2x16unorm pack2x16float unpack4x8snorm " +
                "unpack4x8unorm unpack2x16snorm unpack2x16unorm unpack2x16float"
            ),
            blockKeywords: words("case else for if loop switch while fn struct"),
            defKeywords: words("fn struct"),
            typeFirstDefinitions: true,
            atoms: words("true false"),
            hooks: {
                "@": function (stream) {
                    stream.eatWhile(/[\w_]/);
                    return "meta";
                }
            }
        });
    }

    registerWgslMode();

    function refreshSoon() {
        if (!editor) return;
        window.requestAnimationFrame(function () {
            if (editor) editor.refresh();
        });
    }

    window.ShaderEditorInit = function (hostId, callback) {
        var host = document.getElementById(hostId);
        if (!host || editor || !window.CodeMirror) return;

        onChange = callback;
        editor = CodeMirror(host, {
            value: "",
            mode: "text/x-wgsl",
            theme: "shaderlab",
            lineNumbers: true,
            lineWrapping: false,
            indentUnit: 4,
            tabSize: 4,
            indentWithTabs: false,
            smartIndent: true,
            electricChars: true,
            autoCloseBrackets: true,
            matchBrackets: true,
            styleActiveLine: true,
            viewportMargin: 30,
            scrollbarStyle: "native",
            extraKeys: {
                "Ctrl-Enter": function () {
                    window.dispatchEvent(new KeyboardEvent("keydown", {
                        key: "Enter", code: "Enter", ctrlKey: true, bubbles: true
                    }));
                },
                "Cmd-Enter": function () {
                    window.dispatchEvent(new KeyboardEvent("keydown", {
                        key: "Enter", code: "Enter", metaKey: true, bubbles: true
                    }));
                },
                "Ctrl-S": function () {
                    window.dispatchEvent(new KeyboardEvent("keydown", {
                        key: "s", code: "KeyS", ctrlKey: true, bubbles: true
                    }));
                },
                "Cmd-S": function () {
                    window.dispatchEvent(new KeyboardEvent("keydown", {
                        key: "s", code: "KeyS", metaKey: true, bubbles: true
                    }));
                }
            }
        });

        editor.on("change", function () {
            if (!silent && onChange) {
                onChange(editor.getValue());
            }
        });

        if (window.ResizeObserver) {
            resizeObserver = new ResizeObserver(refreshSoon);
            resizeObserver.observe(host);
        }
        window.addEventListener("resize", refreshSoon);
    };

    window.ShaderEditorGet = function () {
        return editor ? editor.getValue() : "";
    };

    window.ShaderEditorSet = function (value) {
        if (!editor) return;
        silent = true;
        editor.setValue(value);
        editor.clearHistory();
        editor.setCursor({ line: 0, ch: 0 });
        editor.scrollTo(0, 0);
        silent = false;
    };

    window.ShaderEditorRefresh = refreshSoon;

    window.ShaderEditorFocus = function () {
        if (editor) editor.focus();
    };

    window.ShaderEditorGotoLine = function (line) {
        if (!editor) return;
        var target = Math.max(0, Number(line) - 1);
        editor.setCursor({ line: target, ch: 0 });
        editor.scrollIntoView({ line: target, ch: 0 }, 80);
        editor.focus();
    };

    window.ShaderEditorLineCount = function () {
        return editor ? editor.lineCount() : 0;
    };
})();
