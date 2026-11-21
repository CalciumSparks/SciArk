# SciArk Android release rules.
# Keep the JNI entry point if/when libsciark_core.so is bundled.
-keep class com.sciark.android.data.NativeCore { *; }

# kotlinx.serialization keeps generated serializers via the plugin.
-keepattributes *Annotation*, InnerClasses
-dontnote kotlinx.serialization.**
