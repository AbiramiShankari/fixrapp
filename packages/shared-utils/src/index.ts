export const formatCurrency=(value:number,currency='INR',locale='en-IN')=>new Intl.NumberFormat(locale,{style:'currency',currency,maximumFractionDigits:0}).format(value);
