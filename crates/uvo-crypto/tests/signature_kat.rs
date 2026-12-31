//! A frozen hybrid-signature known-answer test (KAT) for the UVO signature path.
//!
//! The conformance corpus models signatures away ("a signer is verified unless
//! marked otherwise"), so no frozen vector pinned the one layer a cash system
//! lives or dies on - section 8, idea 1 of the 2026-12-15 audit names exactly
//! this. The KAT freezes a seed, the verifying key it derives, a 32-byte
//! message, the transaction context and the hybrid signature over them, and
//! drives them through the *real* path: the verifier `uvo-hide` registers for
//! suite 1 (HIDE's hybrid Ed25519 and ML-DSA-65), resolved through
//! `uvo-crypto`'s registry exactly as a consumer resolves it.
//!
//! ## Provenance of the frozen values
//!
//! Every value was generated ONCE with this repository's own code, at revision
//! 172698c (2026-12-16), by `uvo_hide::Device::from_seed(KAT_SEED)` plus
//! `Device::sign(KAT_CONTEXT, KAT_MESSAGE)` - the expressions the signing test
//! below re-runs. HIDE 0.10.0 signs deterministically: Ed25519 is deterministic
//! by construction, and `ml-dsa` 0.1.2's `Signer` implementation uses the
//! deterministic ML-DSA variant (`signing.rs`, `raw_sign_deterministic` with an
//! empty rnd), so the signing test that reproduces these exact bytes proves the
//! frozen values still describe this build.
//!
//! This is a VECTOR, never a secret: the seed is public, human-readable test
//! material that signs nothing of value, and its whole point is to live here.
//!
//! ## What the KAT pins
//!
//! * the seed to verifying-key derivation (HIDE's domain-separated HKDF split
//!   of the Ed25519 and ML-DSA-65 halves);
//! * the context/message framing (`bind`) and the hybrid combination - both
//!   halves must verify;
//! * `TX_CONTEXT`'s exact bytes: the positive checks verify through the frozen
//!   literal, and the constant is asserted equal to it;
//! * suite 1's identifier in `uvo-crypto`'s registry, whose resolution is
//!   exact (an unknown identifier is refused, never a fallback).
//!
//! A regression anywhere in that chain makes the frozen signature stop
//! verifying; the negative tests below prove each input is load-bearing.
//!
//! ## Why this is a crate test rather than a file under `conformance/`
//!
//! Every file under `conformance/` is fed to each registered implementation, and
//! the three independent ones model signatures rather than re-implement ML-DSA-65
//! (`docs/limitations.md`, "the independent implementations cover the deterministic
//! core"). A signature vector placed in the corpus could therefore be replayed by
//! exactly one of the four implementations and would have to be excused for the
//! other three, which weakens what the corpus means. The KAT lives beside the crate
//! whose signature path it pins instead, where the same `cargo test --workspace`
//! that runs the corpus runs it, and it freezes its values in this file rather than
//! in `conformance/vectors/`. Idea 1 of the 2026-12-15 audit asked for the corpus;
//! this is the placement that keeps the corpus's guarantee intact, and the
//! deviation is recorded in that document's section 10.

use uvo_crypto::{SignatureVerifier, VerifierRegistry, SUITE_HYBRID_ED25519_ML_DSA_65};
use uvo_hide::{verify_mandate, verify_tx, Device, HybridVerifier, TX_CONTEXT};
use uvo_types::Hash32;

/// The frozen 32-byte test seed. Public test material - a vector, not a secret.
const KAT_SEED: [u8; 32] = *b"UVO/crypto signature KAT seed/v1";

/// The frozen 32-byte message signed under [`KAT_CONTEXT`].
const KAT_MESSAGE: [u8; 32] = *b"UVO/crypto signature KAT message";

/// The frozen context: the literal bytes of `uvo-hide`'s `TX_CONTEXT`.
///
/// The positive checks verify against THIS literal, so changing the constant's
/// value breaks the KAT instead of moving with it.
const KAT_CONTEXT: &[u8] = b"UVO/1.0 transaction";

/// The frozen verifying key derived from [`KAT_SEED`]: the Ed25519 half
/// (32 bytes) followed by the ML-DSA-65 half (1952 bytes).
const KAT_PUBLIC_HEX: &str = concat!(
    "223ce1b8611ac64e1b474fa40329774a8dbbd3b65f2af3dc16cbf2b23befa5ed",
    "a5ed7aa0b1b1060cc2c29a990b1dfb1b0aff7d93f0baa1ad4e230c61e8dca97c",
    "1ee76b79edcc4ee059a2970f01f462bfdfaba16787d03a419348f49df80b0e0c",
    "db838fbc4109892577dbe66db9379f4afebf6fd8e6e6e8a0dab8ac6d38338460",
    "7a1d0558b87d4ae24f225c929c4227913a276e80a3458cce5b63b9e8ae2c81a9",
    "2b92f55b0f78eae8d672bd729fa4b1bdc0a458a0bca41ce1d8e49e3f3b7f20e4",
    "f66e231e3cfb58bc8a94bc69fe89d7bd388cca90a3223319f712c468fbe52ecd",
    "abfe8f383b34eea261abf54e4285e4b91783f46ba117f9d8e6ebfc79647b4a71",
    "6c9526af39221a0f584cde69c8272154cf33a6eb15fc05f16aa9c56153d9eb9e",
    "4eb896c83a39f7c6674456255dec6196dc933f655be590084aaf6f352c520801",
    "8a30bbcd9f3f14c2cc0f1f3f4e3b5c1ccbc2d3adf79225efd346cdadca6d4d8f",
    "dff8eed5b856f3afbaf6b65f170ca402b2ef77976f30e590491088d5fa56bf58",
    "6b6d7c670841c07fa18c4bb6db0d4cba0a7653e701433d6b1539ef174d6432b2",
    "4316866e66e5ad086fe7b3d559224b9d36f05629e462c86cf78bcbe876717ca7",
    "ba31c4a3e8e48ffd214d17398d665cc1fef4f6bc7f1fe18e0123d6548c7417fe",
    "60b1e1e06e92fae30ec9c515f9886df89859e817dff900a8ddfe5b53ed7d6918",
    "69f284d1023d313eeeb36733863f6fa93f1937fa3ec0e57ef2602289a0975d3e",
    "b57aaaea2225d0047e226c407e7aea973fa66fc9266f7a11ffbb94db4db29418",
    "11bd0078aa08f1ea5e95b0d6a5ed58d4ce964e90a21d7ec1acf1eb41050bc683",
    "e839e5d251e7a98fb995c4020db85282d6ebbcd7d690c4cd2d296c723035c129",
    "1446750ab6814e9e2e48a1234bb5c8fc841b4040a165d6269d8d19430b1b9007",
    "d44d928830dd36a418b9b5cea39e0006c1dbaffcc2360e9463a61a73591e5908",
    "269b630d26702f0e79e726523392786bb30ccdc9ddfd14ddc82016fcf1d6aaac",
    "8363b7ba1c9d6aadbfd36fa3e74a6b8ed1929ccdab127a2d8cf4e2fb1d3db0be",
    "af2d59b062db7ed7a9e540eacd6c3d6a098bdb1539a99765d6ec59adb3e9c101",
    "901d105429d67d11a9ed195aaf6939bfda48a779afc8f91b58ee963d81212dff",
    "327f53b1150c0a179b82bf9d57e7a1100cf117e6060de2dd2eb455665a07a2c5",
    "1de4578f45e0bf69038065b307fc1539b54b6355332c582c35e87c4fefaf08cd",
    "9ae9bcbb2507d1464b74676db3ed6e4cbeca6e7bec7a43efbb8dd01acae10c23",
    "b4f104ac93a61335ddae964bc5aee2fb777de9efab405195a9a10d135f6a4eee",
    "42ce55bdd1f7d9ecdbc747a784f4869dd090c92dd6ed50fddcdf1c8d6c22c874",
    "921de1354fde9ceab0447deb8203e845417a173eda662cfdfb84b963fcf6347f",
    "1e03cbd5cdc21600fd4165d649426aec8bd178494ad615e7fdee29e5d0fbd6b8",
    "98bd738ba1a757aba1acc45318aaa59c15f347329bb70768eb6da636c0943aea",
    "de2efef86d7e1f5e2854e0f81fcff121483e5ce5cce82658a396657114a16e79",
    "1400b2419af94c5c73d36025a122f8a49df7beef62dacbca8a216f932fb0387e",
    "d891e0dc4a09215e2d5ab10746e685d3ef4791512af273affa95ab1a742c4d03",
    "d968905f8d7f17ff9c318a1d9d5b92a524e0cdd4b11bd3f71ec5c546d53c4811",
    "94233c1f50a6298464795c6710832a6b90df02ba5c471a63ad4a4d5fd4c7d4ba",
    "4d46d3666fb832063f624b03be6e82ac4125d23e3b1e454af45559ccc78cc461",
    "936559c9e9dd072d9c60cf7ff17c8a32b81776fb45944d55171d4736eeb07655",
    "d68bb467a45bcedd70024947e389351c22d34801fcfc8c90750dcee7014a1a00",
    "faa4432ff33a7fc242f0e18fe7eeb38a21271275e2a25c8956ff4efc71a74398",
    "bb387b08e395bfc402dd27e9b29f0864a2d4156e5399afdce02a8fb97d3c2b38",
    "eed5947c91d1bbeae6cb66ca9aaa7bd860fb50dec8b8c652599597a283535ce6",
    "2e9175929264fa68d7b1f44caa9cd426f904ab5103261ff7ea4d5bd10107895c",
    "d3f78a22d0259c41338c3cb005126065c4ca7b113df130505ae2d1a8a8c499f0",
    "2b3dc086892d75648dd96a7eb56d9e825c66bc312ce55ea7a1f2b3022489ec46",
    "26bf13d68d0daa21dfa76ccae837f396bd1f6c2e60cf1201d6dcf3cf879ea461",
    "be1727439d0656b4bd547c40da549ce2bbaee794af78371115c4cc7b5d7f4f43",
    "2fa118e2b34e2e5d0b5ab5b02be5a06577038b0506cc72aa564cea686b16518c",
    "0d06fee0362931d2f87616ffb4881935452771c9520b527eee7428ed8a7ea8c0",
    "611d99fa3fb54689de8f6e3f690e9227cacfc27f6107188cdb8f1dcf3d531412",
    "d51e93c60afccb3ad86b318989eab1752b2923f070cc0b27a832a2e0ec34823e",
    "5898e7dbd9634afa668033d086faa4150bfb98aac1af0edea835eed151691f38",
    "0ad67f83c396aaddd3d1fe49ea84e96ca8f90cf8928cc8dad9b4eafd2602af71",
    "ed460bec726532c50104ad2ae6229fbe8ebd04b88c4d0878b521220c468c3bba",
    "d1b6aabec6068baa67974c938a7421e61b89e1a761437f55c24558d98ab55a0d",
    "1c37b407d5c1b3665291704f9a1c70669315b3e41508589145a976472728a16e",
    "040639be2d63a21a86be2b766471a35db1acd55eda2e4dc98ef0c918fbad0663",
    "008f57ececc1a92d497ea6c06fe495223d901b4608beb0647bd823de996718aa",
    "216ef935af4f39741df9a115ca7d6a37271a1bc0a1ca24c16f67f9a258b9c432",
);

/// The frozen hybrid signature over [`KAT_CONTEXT`] and [`KAT_MESSAGE`] under
/// [`KAT_SEED`]: the Ed25519 half (64 bytes) followed by the ML-DSA-65 half
/// (3309 bytes).
const KAT_SIGNATURE_HEX: &str = concat!(
    "09c03511647ede57677dcb7b0c6bce8adc4dfce82d9a8a81c8824e981a252a8a",
    "a51240277023555f62a48aa1ca22e3107af70160cc35a64169ecd46fb922c308",
    "19635447daab3c429400f20b9c24b510f163c8d698e09864bd6e944865a7fbb8",
    "57e59e9c4759e3417894496eb6578cfa2a32eed6207f356b088d74e9e7a21b5e",
    "7cf8e9e184dc41ea432e043db1f6d665a3f9ef0b936ede66aa47b72b5023a241",
    "f888a25b80ff3ae2258d667c9080c94d54d10f4d70a7cd5925dbb64107b2581d",
    "2b5838609d233f0b2742cd793b32d6c698876130413d41463a509f384f619f53",
    "81ee334747cb2b211ca13e0f29ba36f89fd25ae8109d4a0e893ed19e8726fa3e",
    "649572c5a40499be24d601aea715cb172ade265812ceccb40f73169b8a648623",
    "c860619e32f85799e4556c99013c22ad610d74b9c3fee192a59a69109f75ac0b",
    "0d385017593e5caac4161ade5be49d3981681ecf467d28cb8db4b501f5dab320",
    "00b3322027f2c97c208d0fb324adbb99adfd4d0311ee59a55543e6ef1ef9a9a3",
    "e9496c4a816c8473d8e58980acecced6ce25394a266483b38e7f6f0352ad9157",
    "cd43d1ee326c65a41f5b1a6c9b9fc03ab11ea4a4b2659e0710d0202b56e88462",
    "cd85dc140cd6507c123e8baba3e3dbfa439fc740615f98aa75b3bb807dbf8be5",
    "32544e7e7afdfb0bfe0fcb4c146fcccdfc462a93b019fb46a3e76358274c191f",
    "d177d31c7c297f0a079f8c578d1f34d59aeb31fa491c2ba29c2e3ea8a298e8bc",
    "6e6fd438d043a554b6d68b2f254b5137b5dbc5fd41a726359c84c16634d36dc1",
    "41f5682aa84910d8dff42bd383ac48e18c1e1856ba57b1e294df5d37818f3c0a",
    "7d2e3135928dcdc64da84fbdc2e754c379cc990a4795bcdaed34bfb39104b8be",
    "902a0db5313634e6c3ba0058927f17f8ada9aecd94784731599ab01a39cec6fd",
    "b0792f20de5261e30d6c2bc0a92af1b03028fcedd31995784c6adede34479323",
    "c908a8a7bf274d18a5a82fa59576d80e5c63a49cb0c3c5d8c548de0099e6f583",
    "9f51be11f6967b7252b4a84a566122ac94654270abac9e21a870364246d56ac2",
    "c0ebbee18585d8d1b233f22ab0a153cd0a2f0e8a82b7669620c25337c5011274",
    "942405ec2826ac0c4a6aaa04c8dc6d98ce5db6431489244780390e5c53122172",
    "06654b676567bd894051b01809674781c825a189a15acda2a216f410fd5dc4a2",
    "aa55c46051f90bf0d2727cf9fe64b060cb6d545c1aefaca8e959ee2e087b1eb4",
    "35fc79c3d101045af113abd4f24d90307dd3302c41df1b2d647224df5dcc0541",
    "0c8b851405ac432c27687c4bf0149b1fdb2dd0a700da0192009f29b539d663b4",
    "13d9565c0a92818a9a0aaba4f0a52683a0d27e9bd2a90afbe8931c97059c6640",
    "af6e528884c9aa28d93c3ddfcd934d240e886c86cc6a315551d8c72413fcbf5c",
    "84930d6db28d16d1ec2cfe316e41ac1e5098ddba9ba835053a98f76685f255bf",
    "3b07ff74aff44ef06264f4cb21a3c9e367a89081344ce3b2703b783af21a503e",
    "72fec1b637e737645edbbf5339f307f8c30e7e8eca06f63904a924c57bddd2c5",
    "7b2843faf82981b1fc535c9652fc9b95ee3f280582261289cbe4f677923279a4",
    "47882511d3f2b9121490eab6adf27998f13a540abf42f7f00f4a50777f5f15e1",
    "1f7599ad3c37c1f79d646ea03a7028efdc8d1850d7161e5d5912e03ac2bd1070",
    "437f4c5b7bb2ac888258bcd112432946764eb4d7ff3a8c00ca87cf6f637727db",
    "fe9fb9479b1a8b1f0e015a9851be477589e6070cf12efc43ae9d0bcf07c4cde6",
    "10480a8b64754747549c6d6af7d8704cb2f6703505816672452018a2528ab568",
    "dacf677abcb99677adfc3a0bac4970f019fe699acc2bdab0f3d25bee9c65eb43",
    "6012047a4ff25e066556f34f9efc827da385c90d9032da12471f537fd4d1eb9c",
    "ceed7908e9189895ffcea39ff65a9ca95278acf35c80c2ac4116b37e3cd8d5fe",
    "16d33012a070641576c02aa2385e02bc82b9dca6d5a22a5f68db67e3a6899390",
    "4292d6b6a78967aae58bfd6d9fcccb63bcf85056c92a3cbffeb4340f4b6dc1f6",
    "b6e53e257412485eba74651115401b387ed1fdd9f459587288bf7decf4114a18",
    "50e2276fe675215294eb744f97139b6074a2c18cfa4205be3a30c0990df154f3",
    "c8cf1d3d239c244dfa0dcfb159c3ca055a4afa3544a6b2e3073643d25b240c72",
    "ce373d91c373a19a44e3d0ccdbc5b4b53e27adcda04c7c3323996e434020c97e",
    "26b42421de100eb6b52b7ab8ce89d7640aa58cf99c41f7bb27c4f6c5ee333216",
    "ffb77a34c1b0b88b1c0365b958f05d5a7a719ac3967d75cd94be59eaac624f06",
    "518dad66407f08629fbbc26948804cc3ec67db4927e7994c4df4456327679f94",
    "2d120d0c3be96f2ae49dc5538e38b484bf398c27103033c67465739844b49d4f",
    "c2bde8f87b9717ff491d5ada4cb2aef78fae3c4a29ddb4d4c943c547986191b6",
    "5b75158d8dcc1cb5cb649991558311ca63edb12ab2a62ee953d0904e0870313b",
    "e986a32b979396f46955797904e68af6420b1028a543366e29dc4df013d29400",
    "ca8926678eae5b301c402d311d7b6b93d1cbbb4b1b29989583703ac0c4f2dd90",
    "7ae5f776b33edd4770ea67f25ef73737775e142e5cdaf1e0de3620677bf5211b",
    "8b480bcf84713e51f2eba1bf8f94122160b077c12d467c386e788c5bd952c607",
    "e0f762e65565aeb7f50e612e1391336bcfb977dd1efa580b3036620b9d1a0819",
    "d163b1560cd428b04abc5d1ef9d0312bd5db09591a5b20db988d5c056b6699f0",
    "321ec36d8401be61b3ccca7feb0015b66aa523ba8c0a707a8ab71e7c00a60029",
    "2a24b61619662301d374f3e04390b99532d29e440953ce580b3beb733c524fbe",
    "a60df3bc2787dc589b7af0f5c21600f2db0c91246e841919209d1961c30b4bee",
    "8e833429f4cf78cd690c5d493253cfc6fdef13495de55911dd1ff26af0fbd3a5",
    "50344aac47e85f25873336acac6d864488e25ce50a13b8011dffc6765ba7e446",
    "c54d5b19e040dc62c05be613e82f87d81098f1070ea576dfeab04054e51e54f0",
    "dd7794543a50dbfeef9c18e33b509ada4cd3ba1c4b0064117921c7a8958a4144",
    "987ed01bf076c3aa21a21df20ee2d1850530a22af52406cff6125e907cc93955",
    "3fad6411239d060f924aae7080d9b093fef3fb2863803b78b87a8ed02087abd4",
    "67be15f019aadb73e1ea52d85f12b14677762c598e8f4051201070493fba88e9",
    "50d706e82162c20d22788e73cc419e634099655088f2ab2b84888e909b4b8150",
    "eca6629afa3260b3b8d01080ba95dda015a255bdf7db59217102978dd0736922",
    "b6e211e9500db571ec30beecfadf27d101fb8bd6f0b23b635494702183903839",
    "fa152d52b425fffc9fcb01913eac0929763900215051d2bf7fa41e8b9fb382f1",
    "6d4c70ffd192f3e3b5b968e4f4224222a6d7b4eae05f1adafe076df35fa57f68",
    "3e1233fd88fe801b4fc8f1672eb09bf7017dd45eb5a9871e2cca8c835ee90481",
    "703aacad41ed37f2f805b107d756b646e604cb11f9b37b1fb8d750b8064feac1",
    "5d11442031f3ae057a011c3ba78c2d44bf6c981283cf7f3344fe7a4b73b20ce1",
    "79836afea7c4b3dce8503acf35543f5f404b0e2ba51dbeaa16cfde2200a805b3",
    "abe24a698b4490cff5cdb52f11a49e0d7bcf82160256f0d4b6f64e3a4b1b95e5",
    "052a7ae160889ac7167d7c2b135ec66360a495d6b150d9b9613544d57add4ff1",
    "d2a66643acc9c5d4009df56cc33bd51020f6b3cf878aca5314bfdae6bace241e",
    "b5c3688a9813a8aea714b39367d539288d8d6e0c32df5aae5e13cd3ecae65ac3",
    "e657135a303d12dbb136dd5d0fa770691278a298a662ca4dc034ac19363a38a3",
    "258d3f685dfe630d5ad47ba559d3b2895a18c2f752c8346fe8114e2f023ce7a8",
    "e6a7082fc594d37be1a4882ad87197fdc30c2d615093966fc8fcff9e5ef93d62",
    "6fc5bea9136014d45c666d49db815a9c24558e2f1eb1e948cb519098ba838c1d",
    "a152b917e5079392b222d0720881279490e0b5271ea30c85cb761498232ce8aa",
    "cb6c5c281a00b42ec91409e6b093687340961009abbfc2687370f8d186010686",
    "226b64601b229b9e558e13ce18e6c557296c57d1118d3b93fff16e5d503805e2",
    "623307080179f79254dbac836025b681d078869187d638db9e4e04c7f2c753b2",
    "6cbf68477a8ca69e3b47c9ae6c27c3b9bed4144a5387219437ad71e4baa4742e",
    "b70339d9290b3bd9d038a98db75f21f196b4f3958393db61dea18f8501d0adc6",
    "7dc663d4347e968148677c80f2a440d2faf7ce44cd6b67e3475da1967e37412c",
    "c68a96f8165fe3091cf0904f49b6797269782801d54f422b710220781cb3ac03",
    "bb1bdb03ebe0a3fc1fd48804ce87e85ff717a724728825ee96585d62f181481f",
    "5827ced8e26a1c1d6545aa9f9a5a199202a0dacc1e55afa7000f100f76ba18cd",
    "b32f4acb4b4b8bca3c7ea87359729c460ca78d52b5b64d2ed4518e5468f4946d",
    "471dd9c893649e5bb8607200d03cc3de2cfd53a347d605ab0bf4da7ce185db6b",
    "d272b18c666b635e9df63d08bb9ccc7affd9caab6d24e1d3a1043a1b291e73bd",
    "f7b8a8b40883d66029ea1e78810cea154887423825f93ccb3247f68ef8e9f02f",
    "05f6bc3831ec4369c66b9599f6d967741e2e5688d1000f68797c04195d629ccc",
    "09279ac4fb1217404e7580d3d5db0b171a4b67f4ff0000000000000000000000",
    "00000000000000050a10151e25",
);

/// Decode lowercase hex into bytes. Panics on a bad pair, which can only be a
/// corrupt KAT in this file rather than an external input.
fn from_hex(text: &str) -> Vec<u8> {
    assert!(text.len().is_multiple_of(2), "hex length is even");
    (0..text.len() / 2)
        .map(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).expect("hex pair"))
        .collect()
}

/// The frozen KAT verifies through the real hybrid path: HIDE's verifier for
/// suite 1, resolved through `uvo-crypto`'s registry exactly as a consumer
/// resolves it, plus the adapter's own `verify_tx` entry point.
#[test]
fn the_frozen_kat_verifies_through_the_real_hybrid_path() {
    let public = from_hex(KAT_PUBLIC_HEX);
    let signature = from_hex(KAT_SIGNATURE_HEX);
    assert_eq!(
        public.len(),
        1984,
        "the frozen verifying key must be Ed25519 (32) and ML-DSA-65 (1952)"
    );
    assert_eq!(
        signature.len(),
        3373,
        "the frozen signature must be Ed25519 (64) and ML-DSA-65 (3309)"
    );
    assert_eq!(
        TX_CONTEXT, KAT_CONTEXT,
        "uvo-hide::TX_CONTEXT no longer carries the frozen context bytes"
    );

    let mut registry = VerifierRegistry::new();
    registry.register(Box::new(HybridVerifier));
    let verifier = registry
        .get(SUITE_HYBRID_ED25519_ML_DSA_65)
        .expect("suite 1 must resolve once the hybrid verifier is registered");
    assert_eq!(verifier.algorithm(), SUITE_HYBRID_ED25519_ML_DSA_65);

    verifier
        .verify(KAT_CONTEXT, &KAT_MESSAGE, &public, &signature)
        .expect("the frozen KAT must verify through the registry-resolved hybrid verifier");

    verify_tx(&public, Hash32(KAT_MESSAGE), &signature)
        .expect("the frozen KAT must verify through verify_tx");
}

/// The signing half: HIDE signs deterministically, so the frozen seed
/// re-derives the frozen key and signing the frozen message twice reproduces
/// the frozen signature byte for byte.
#[test]
fn the_frozen_kat_is_reproduced_by_deterministic_signing() {
    let public = from_hex(KAT_PUBLIC_HEX);
    let signature = from_hex(KAT_SIGNATURE_HEX);

    let device = Device::from_seed(&KAT_SEED).expect("the frozen 32-byte seed is valid");
    assert_eq!(
        device.verifying().to_bytes()[..],
        public[..],
        "the frozen seed must re-derive the frozen verifying key"
    );

    let first = device.sign(KAT_CONTEXT, &KAT_MESSAGE);
    let second = device.sign(KAT_CONTEXT, &KAT_MESSAGE);
    assert_eq!(
        first.bytes, second.bytes,
        "signing the same input twice must produce the same signature"
    );
    assert_eq!(
        first.bytes, signature,
        "signing must reproduce the frozen signature exactly"
    );
    assert_eq!(
        first.algorithm, SUITE_HYBRID_ED25519_ML_DSA_65,
        "the adapter must stamp suite 1 on the signature"
    );

    let via_entry_point = uvo_hide::sign_tx(&device, Hash32(KAT_MESSAGE));
    assert_eq!(
        via_entry_point.bytes, signature,
        "sign_tx must reproduce the frozen signature exactly"
    );
}

/// A bit flipped in either half of the frozen signature must be refused: both
/// halves are load-bearing, which is the hybrid's whole security argument.
#[test]
fn a_bit_flipped_in_either_half_of_the_signature_is_refused() {
    let public = from_hex(KAT_PUBLIC_HEX);
    let signature = from_hex(KAT_SIGNATURE_HEX);

    let mut in_ed25519 = signature.clone();
    in_ed25519[0] ^= 0x01;
    assert!(
        verify_tx(&public, Hash32(KAT_MESSAGE), &in_ed25519).is_err(),
        "a bit flipped in the Ed25519 half of the signature must be refused"
    );

    let mut in_ml_dsa = signature.clone();
    in_ml_dsa[64] ^= 0x01;
    assert!(
        verify_tx(&public, Hash32(KAT_MESSAGE), &in_ml_dsa).is_err(),
        "a bit flipped in the ML-DSA-65 half of the signature must be refused"
    );
}

/// A changed message must be refused.
#[test]
fn a_changed_message_is_refused() {
    let public = from_hex(KAT_PUBLIC_HEX);
    let signature = from_hex(KAT_SIGNATURE_HEX);

    let mut message = KAT_MESSAGE;
    message[0] ^= 0x01;
    assert!(
        verify_tx(&public, Hash32(message), &signature).is_err(),
        "the frozen signature must not verify for a message with one bit flipped"
    );

    let mut message = KAT_MESSAGE;
    message[31] ^= 0x01;
    assert!(
        verify_tx(&public, Hash32(message), &signature).is_err(),
        "the frozen signature must not verify for a message whose last bit flipped"
    );
}

/// A changed context must be refused: domain separation is what stops a
/// transaction signature from being replayed as a mandate signature.
#[test]
fn a_changed_context_is_refused() {
    let public = from_hex(KAT_PUBLIC_HEX);
    let signature = from_hex(KAT_SIGNATURE_HEX);

    assert!(
        verify_mandate(&public, Hash32(KAT_MESSAGE), &signature).is_err(),
        "the frozen transaction signature must be refused under the mandate context"
    );

    let mut context = KAT_CONTEXT.to_vec();
    context[0] ^= 0x01;
    assert!(
        HybridVerifier
            .verify(&context, &KAT_MESSAGE, &public, &signature)
            .is_err(),
        "the frozen signature must not verify under a context with one bit flipped"
    );
}

/// A changed public key must be refused: one bit flipped, and a key derived
/// from a different seed.
#[test]
fn a_changed_public_key_is_refused() {
    let signature = from_hex(KAT_SIGNATURE_HEX);
    let public = from_hex(KAT_PUBLIC_HEX);

    let mut flipped = public.clone();
    let last = flipped.len() - 1;
    flipped[last] ^= 0x01;
    assert!(
        verify_tx(&flipped, Hash32(KAT_MESSAGE), &signature).is_err(),
        "the frozen signature must not verify under a public key with one bit flipped"
    );

    let mut other_seed = KAT_SEED;
    other_seed[0] ^= 0x01;
    let other = Device::from_seed(&other_seed).expect("the modified seed is still 32 bytes");
    assert!(
        verify_tx(
            &other.verifying().to_bytes(),
            Hash32(KAT_MESSAGE),
            &signature
        )
        .is_err(),
        "the frozen signature must not verify under a different device's key"
    );
}
