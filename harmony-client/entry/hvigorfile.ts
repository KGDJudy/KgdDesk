import { hapTasks, OhosPluginId, OhosHapContext } from '@ohos/hvigor-ohos-plugin';
import { hvigor } from '@ohos/hvigor';

const { preserveAppIcon } = require('../tools/preserve-app-icon.cjs');
const { configureSunshineTest } = require('../tools/sunshine-preview-build.cjs');
const { packageArtifact } = require('../tools/package-artifact.cjs');
hvigor.afterNodeEvaluate(node => {
  const context = node.getContext(OhosPluginId.OHOS_HAP_PLUGIN) as OhosHapContext | undefined;
  if (context && context.getModuleName() === 'entry') configureSunshineTest(context);
  // Preserve the approved opaque source after SDK validation/conversion and
  // before packaging (also covers cached resource tasks on incremental builds).
  // SDK >= 26 runs restool (icon conversion) in `CompileResource`; older SDKs
  // did it inside `ProcessResource`. Hook whichever of the two compiles resources.
  const resourceTask = node.getTaskByName('default@CompileResource')
    ?? node.getTaskByName('default@ProcessResource');
  resourceTask?.afterRun(() => preserveAppIcon(node.getNodePath()));
  node.getTaskByName('default@PackageHap')?.beforeRun(() => preserveAppIcon(node.getNodePath()));
  // 产出可区分的发布包名：dist/KgdDesk-<版本>-<versionCode>.hap
  node.getTaskByName('default@SignHap')?.afterRun(() => packageArtifact(node.getNodePath()));
  // SignHap 命中缓存时上面的钩子不会触发，assembleHap 结束时再兜一次
  node.getTaskByName('assembleHap')?.afterRun(() => packageArtifact(node.getNodePath()));
});

export default {
  system: hapTasks, /* Built-in plugin of Hvigor. It cannot be modified. */
  plugins: []       /* Custom plugin to extend the functionality of Hvigor. */
}
