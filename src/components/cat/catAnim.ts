// Datos de animación del gatito (extraídos de gatito-animado-mejorado.html).
// Las capas/pivotes/keys originales son para la esquina derecha; AdCat.tsx
// genera la variante espejo para la izquierda invirtiendo movimientos (x y
// rotaciones) sin reflejar las piezas del dibujo.
export type CatLayerDef = { id: string; sel: string; p: [number, number]; def?: Record<string, number> };
export type CatKey = { t: number; v: Record<string, number>; e?: string };

export const CAT_LAYERS: CatLayerDef[] = [{"id":"body","sel":".cat-motion","p":[214,330]},{"id":"tail","sel":"#tail","p":[272,300]},{"id":"ears","sel":"#ears","p":[214,320]},{"id":"earL","sel":".ear-left","p":[174,180]},{"id":"earR","sel":".ear-right","p":[254,180]},{"id":"torso","sel":"#torso","p":[214,320]},{"id":"legs","sel":"#legs","p":[214,312]},{"id":"upper","sel":"#upper","p":[214,320]},{"id":"pawL","sel":".paw-left","p":[174,262]},{"id":"pawR","sel":".paw-right","p":[254,262]},{"id":"eyes","sel":"#eyes","p":[214,206]},{"id":"eyeL","sel":"#eye-l","p":[173,206]},{"id":"eyeR","sel":"#eye-r","p":[255,206]},{"id":"open","sel":".eye-open","p":[214,206]},{"id":"happy","sel":".eye-happy","p":[214,206],"def":{"o":0}},{"id":"mouth","sel":"#mouth","p":[214,204]},{"id":"whL","sel":".whiskers-left","p":[152,226]},{"id":"whR","sel":".whiskers-right","p":[276,226]},{"id":"bubble","sel":"#bubble","p":[339,240]}];
export const CAT_PIVOTS: Record<string, [number, number]> = {"pawL":[174,276],"pawR":[254,276],"tail":[270,300]};
export const CAT_KEYS: Record<string, CatKey[]> = {"upper":[{"t":1.55,"v":{"y":0,"r":0},"e":"suave"},{"t":2.15,"v":{"y":-1.6,"r":-1.1},"e":"suave"},{"t":2.9,"v":{"y":-1.1,"r":0.8},"e":"suave"},{"t":3.65,"v":{"y":-1.8,"r":-1},"e":"suave"},{"t":4.45,"v":{"y":-0.8,"r":0.7},"e":"suave"},{"t":5.4,"v":{"y":0,"r":0},"e":"suave"}],"body":[{"t":0,"v":{"x":64,"y":204,"r":4,"sx":0.94,"sy":1.06},"e":"salida"},{"t":0.72,"v":{"x":-3,"y":-7,"r":-7,"sx":1.04,"sy":0.96},"e":"rebote"},{"t":1.15,"v":{"x":0,"y":0,"r":-3,"sx":1,"sy":1},"e":"suave"},{"t":2.1,"v":{"y":2,"r":-2,"sx":1.008,"sy":0.992},"e":"suave"},{"t":3.1,"v":{"y":-1,"r":-3,"sx":0.995,"sy":1.005},"e":"suave"},{"t":4.2,"v":{"y":2,"r":-2,"sx":1.008,"sy":0.992},"e":"suave"},{"t":5.3,"v":{"y":-1,"r":-3,"sx":0.995,"sy":1.005},"e":"suave"},{"t":6.5,"v":{"y":1,"r":-2,"sx":1.005,"sy":0.995},"e":"suave"},{"t":7.4,"v":{"y":0,"r":-3,"sx":1,"sy":1},"e":"suave"},{"t":8.35,"v":{"x":-3,"y":-6,"r":-6,"sx":1.03,"sy":0.97},"e":"rebote"},{"t":9.2,"v":{"x":64,"y":204,"r":4,"sx":0.94,"sy":1.06},"e":"suave"}],"tail":[{"t":0,"v":{"r":-7,"y":0},"e":"suave"},{"t":0.8,"v":{"r":7,"y":-2},"e":"suave"},{"t":1.6,"v":{"r":13,"y":0},"e":"suave"},{"t":2.4,"v":{"r":4,"y":2},"e":"suave"},{"t":3.2,"v":{"r":-11,"y":1},"e":"suave"},{"t":4,"v":{"r":-13,"y":-1},"e":"suave"},{"t":4.8,"v":{"r":-3,"y":-2},"e":"suave"},{"t":5.6,"v":{"r":10,"y":0},"e":"suave"},{"t":6.4,"v":{"r":13,"y":2},"e":"suave"},{"t":7.2,"v":{"r":3,"y":1},"e":"suave"},{"t":8,"v":{"r":-9,"y":-1},"e":"suave"},{"t":9.2,"v":{"r":-7,"y":0},"e":"suave"}],"pawL":[{"t":0,"v":{"x":0,"y":0,"r":0},"e":"suave"},{"t":1.25,"v":{"x":0,"y":0,"r":0},"e":"suave"},{"t":1.75,"v":{"x":-29,"y":-56,"r":145},"e":"rebote"},{"t":2.15,"v":{"x":-30,"y":-61,"r":170},"e":"suave"},{"t":2.55,"v":{"x":-34,"y":-58,"r":150},"e":"suave"},{"t":2.95,"v":{"x":-30,"y":-61,"r":170},"e":"suave"},{"t":3.35,"v":{"x":-34,"y":-58,"r":150},"e":"suave"},{"t":3.75,"v":{"x":-30,"y":-61,"r":170},"e":"suave"},{"t":4.15,"v":{"x":-34,"y":-58,"r":150},"e":"suave"},{"t":4.55,"v":{"x":-30,"y":-61,"r":170},"e":"suave"},{"t":5.05,"v":{"x":-29,"y":-56,"r":145},"e":"suave"},{"t":5.65,"v":{"x":0,"y":0,"r":0},"e":"rebote"},{"t":9.2,"v":{"x":0,"y":0,"r":0},"e":"suave"}],"pawR":[{"t":0,"v":{"x":0,"y":0,"r":0},"e":"suave"},{"t":1.2,"v":{"x":1,"y":1,"r":-2},"e":"suave"},{"t":3.5,"v":{"x":2,"y":2,"r":2},"e":"suave"},{"t":6.2,"v":{"x":0,"y":1,"r":-2},"e":"suave"},{"t":9.2,"v":{"x":0,"y":0,"r":0},"e":"suave"}],"open":[{"t":0,"v":{"o":1},"e":"escalon"},{"t":1.05,"v":{"o":0},"e":"escalon"},{"t":1.22,"v":{"o":1},"e":"escalon"},{"t":3.25,"v":{"o":0},"e":"escalon"},{"t":3.43,"v":{"o":1},"e":"escalon"},{"t":5.65,"v":{"o":0},"e":"escalon"},{"t":5.83,"v":{"o":1},"e":"escalon"},{"t":7.7,"v":{"o":0},"e":"escalon"},{"t":7.9,"v":{"o":1},"e":"escalon"}],"happy":[{"t":0,"v":{"o":0},"e":"escalon"},{"t":1.05,"v":{"o":1},"e":"escalon"},{"t":1.22,"v":{"o":0},"e":"escalon"},{"t":3.25,"v":{"o":1},"e":"escalon"},{"t":3.43,"v":{"o":0},"e":"escalon"},{"t":5.65,"v":{"o":1},"e":"escalon"},{"t":5.83,"v":{"o":0},"e":"escalon"},{"t":7.7,"v":{"o":1},"e":"escalon"},{"t":7.9,"v":{"o":0},"e":"escalon"}],"bubble":[{"t":0,"v":{"sx":0.2,"sy":0.2,"o":0},"e":"suave"},{"t":1.35,"v":{"sx":0.2,"sy":0.2,"o":0},"e":"salida"},{"t":1.8,"v":{"sx":1.05,"sy":1.05,"o":1},"e":"rebote"},{"t":2.1,"v":{"sx":1,"sy":1,"o":1},"e":"suave"},{"t":6.8,"v":{"sx":1,"sy":1,"o":1},"e":"suave"},{"t":7.25,"v":{"sx":0.2,"sy":0.2,"o":0},"e":"entrada"}],"earL":[{"t":0,"v":{"r":0},"e":"suave"},{"t":3.5,"v":{"r":-12},"e":"rebote"},{"t":3.95,"v":{"r":3},"e":"suave"},{"t":4.35,"v":{"r":0},"e":"suave"},{"t":6.1,"v":{"r":-7},"e":"suave"},{"t":6.5,"v":{"r":0},"e":"suave"}],"earR":[{"t":0,"v":{"r":0},"e":"suave"},{"t":2.8,"v":{"r":7},"e":"suave"},{"t":3.2,"v":{"r":-3},"e":"suave"},{"t":3.6,"v":{"r":0},"e":"suave"},{"t":6.1,"v":{"r":5},"e":"suave"},{"t":6.5,"v":{"r":0},"e":"suave"}],"mouth":[{"t":0,"v":{"y":0,"sy":1},"e":"suave"},{"t":1.8,"v":{"y":-1,"sy":1.08},"e":"suave"},{"t":2.4,"v":{"y":0,"sy":1},"e":"suave"},{"t":5.7,"v":{"y":-1,"sy":1.05},"e":"suave"},{"t":6.3,"v":{"y":0,"sy":1},"e":"suave"}],"whL":[{"t":0,"v":{"r":0},"e":"suave"},{"t":2,"v":{"r":-4},"e":"suave"},{"t":2.8,"v":{"r":3},"e":"suave"},{"t":3.6,"v":{"r":-3},"e":"suave"},{"t":4.4,"v":{"r":2},"e":"suave"},{"t":5.2,"v":{"r":0},"e":"suave"}],"whR":[{"t":0,"v":{"r":0},"e":"suave"},{"t":2,"v":{"r":4},"e":"suave"},{"t":2.8,"v":{"r":-3},"e":"suave"},{"t":3.6,"v":{"r":3},"e":"suave"},{"t":4.4,"v":{"r":-2},"e":"suave"},{"t":5.2,"v":{"r":0},"e":"suave"}]};
export const CAT_DURATION = 9.2;
export const CAT_WAIT = 2.2;
// Saludos del globito (v0.96.1): al menos 5 textos distintos que invitan a
// donar. Se elige uno al azar en cada visita, sin repetir el de la anterior.
// Son cortos para que entren en el globito junto al gato; si alguno es más
// largo, AdCat achica la tipografía lo justo.
export const CAT_GREETINGS_ES = [
  "¡Hola! ¿Un café? 💜",
  "Apoya a MoHov 💜",
  "¿Me invitas un café?",
  "Ko-fi te espera 💜",
  "PayPal también 💜",
  "Donar ayuda mucho 💜",
  "Gracias por tu apoyo",
  "Tu donación motiva ✨",
  "¡Invítame un café! ☕",
];
export const CAT_GREETINGS_EN = [
  "Hi! Coffee? 💜",
  "Support MoHov 💜",
  "Buy me a coffee?",
  "Ko-fi is waiting 💜",
  "PayPal works too 💜",
  "Donations help 💜",
  "Thanks for the help 💜",
  "You keep me going ✨",
  "Treat me to coffee ☕",
];
// Compatibilidad con el primer saludo de cada idioma.
export const CAT_GREETING_ES = CAT_GREETINGS_ES[0];
export const CAT_GREETING_EN = CAT_GREETINGS_EN[0];
