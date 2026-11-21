# SciArk Android release rules.
# JNI 入口的类名/包名必须与 Rust 导出符号一致（com.sciark.core.NativeCore），
# 因此连同 native 方法一起保留；R8 不得改名或裁剪。
-keep class com.sciark.core.NativeCore { *; }

# kotlinx.serialization keeps generated serializers via the plugin.
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.**
